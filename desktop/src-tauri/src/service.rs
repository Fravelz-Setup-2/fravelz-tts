//! Un trabajo de síntesis a la vez, con cancelación y salidas identificadas.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

use crate::audio;
use crate::engines::{CloneOptions, Engine, Progress, SynthRequest};
use crate::error::{AppError, ErrorCode, Result};
use crate::naming::{self, PartialFile};
use crate::paths::script_command;
use crate::voices::{self, EngineKind};

pub const RATE_MIN: u16 = 50;
pub const RATE_MAX: u16 = 200;
pub const RATE_STEP: u16 = 5;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SynthInput {
    pub text: String,
    pub voice_id: String,
    pub rate_percent: u16,
    /// Solo lo usa Chatterbox.
    #[serde(default)]
    pub clone: CloneOptions,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum SynthEvent {
    Started {
        job_id: String,
    },
    /// Solo lo envían los modelos locales de Python.
    Progress(Progress),
    Finished {
        output_id: String,
        name: String,
        duration_ms: u64,
    },
    Failed {
        error: AppError,
    },
    Cancelled,
}

struct ActiveJob {
    id: String,
    cancel: CancellationToken,
}

/// Un motor por cada `EngineKind`.
pub struct Engines {
    pub online: Arc<dyn Engine>,
    pub offline: Arc<dyn Engine>,
    pub kokoro: Arc<dyn Engine>,
    pub chatterbox: Arc<dyn Engine>,
    pub melo: Arc<dyn Engine>,
}

pub struct SynthService {
    output_dir: PathBuf,
    engines: Engines,
    active: Mutex<Option<ActiveJob>>,
    outputs: Mutex<HashMap<String, PathBuf>>,
    sequence: AtomicU64,
}

/// Ajusta la velocidad al rango y al paso que admite la app.
pub fn normalize_rate(percent: u16) -> u16 {
    let percent = percent.clamp(RATE_MIN, RATE_MAX);
    (percent + RATE_STEP / 2) / RATE_STEP * RATE_STEP
}

impl SynthService {
    pub fn new(output_dir: PathBuf, engines: Engines) -> Self {
        Self {
            output_dir,
            engines,
            active: Mutex::new(None),
            outputs: Mutex::new(HashMap::new()),
            sequence: AtomicU64::new(1),
        }
    }

    pub fn engine(&self, kind: EngineKind) -> &Arc<dyn Engine> {
        match kind {
            EngineKind::Online => &self.engines.online,
            EngineKind::Offline => &self.engines.offline,
            EngineKind::Kokoro => &self.engines.kokoro,
            EngineKind::Chatterbox => &self.engines.chatterbox,
            EngineKind::Melo => &self.engines.melo,
        }
    }

    /// Valida y arranca el trabajo. Lo que se puede saber de antemano falla
    /// aquí; el resto llega como evento. Debe llamarse dentro de Tokio.
    pub fn start(
        self: &Arc<Self>,
        input: SynthInput,
        events: impl Fn(SynthEvent) + Send + Sync + 'static,
    ) -> Result<String> {
        let text = input.text.trim();
        if text.is_empty() {
            return Err(AppError::new(
                ErrorCode::EmptyText,
                "Escribe o pega un texto primero",
            ));
        }
        let voice = voices::find(&input.voice_id)
            .ok_or_else(|| AppError::new(ErrorCode::VoiceUnknown, "Esa voz no existe"))?;
        let request = SynthRequest {
            text: text.to_owned(),
            voice,
            rate_percent: normalize_rate(input.rate_percent),
            clone: input.clone.normalized(),
        };
        // Antes que la memoria: el trabajo en curso es justo lo que la ocupa.
        if self.active.lock().unwrap().is_some() {
            return Err(busy());
        }
        self.engine(voice.engine).check_request(&request)?;

        let id = self.sequence.fetch_add(1, Ordering::Relaxed).to_string();
        let cancel = CancellationToken::new();
        {
            let mut active = self.active.lock().unwrap();
            if active.is_some() {
                return Err(busy());
            }
            *active = Some(ActiveJob {
                id: id.clone(),
                cancel: cancel.clone(),
            });
        }

        let service = Arc::clone(self);
        let job = id.clone();
        tokio::spawn(async move {
            events(SynthEvent::Started {
                job_id: job.clone(),
            });
            let result = service.run(&job, &request, &cancel, &events).await;
            // Se libera antes de avisar: quien recibe el evento ya puede
            // empezar otro trabajo.
            *service.active.lock().unwrap() = None;
            events(match result {
                Ok(event) => event,
                Err(error) if error.code == ErrorCode::Cancelled => SynthEvent::Cancelled,
                Err(error) => SynthEvent::Failed {
                    error: service.suggest_offline(request.voice.engine, error),
                },
            });
        });
        Ok(id)
    }

    async fn run(
        &self,
        job: &str,
        request: &SynthRequest,
        cancel: &CancellationToken,
        events: &(impl Fn(SynthEvent) + Send + Sync),
    ) -> Result<SynthEvent> {
        let dir = ensure_dir(&self.output_dir)?;
        let engine = self.engine(request.voice.engine);
        let extension = engine.extension();
        let stem = naming::stem(&request.text, chrono::Local::now().naive_local());
        let partial = PartialFile::new(dir, job, extension);

        let report = |progress| events(SynthEvent::Progress(progress));
        engine
            .synthesize(request, partial.path(), cancel, &report)
            .await?;
        let duration = probe(partial.path()).await?;
        if cancel.is_cancelled() {
            return Err(AppError::cancelled());
        }
        let path = partial
            .publish(dir, &stem, extension)
            .map_err(|error| AppError::io("No se pudo guardar el audio", &error))?;

        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let event = SynthEvent::Finished {
            output_id: job.to_owned(),
            name: name.into_owned(),
            duration_ms: duration.as_millis() as u64,
        };
        self.outputs.lock().unwrap().insert(job.to_owned(), path);
        Ok(event)
    }

    /// Si falla el motor en línea por algo ajeno al guion, ofrece Piper. Mira
    /// el motor del trabajo, no el que esté elegido ahora en la interfaz.
    fn suggest_offline(&self, engine: EngineKind, error: AppError) -> AppError {
        let external = matches!(
            error.code,
            ErrorCode::Network | ErrorCode::EdgeRejected | ErrorCode::Timeout
        );
        if engine != EngineKind::Online || !external {
            return error;
        }
        let ready = voices::VOICES
            .iter()
            .filter(|voice| voice.engine == EngineKind::Offline)
            .any(|voice| self.engines.offline.check(voice).is_ok());
        let escape = if ready {
            "Usa el motor local (Piper), que no necesita red".to_owned()
        } else {
            format!(
                "El motor local (Piper) no necesita red. Para instalarlo: {}",
                script_command("install-voices.sh")
            )
        };
        let hint = match &error.hint {
            Some(hint) => format!("{escape}. {hint}"),
            None => escape,
        };
        error.with_hint(hint)
    }

    /// Pide la cancelación. El evento `cancelled` llega cuando ya no quedan ni
    /// el proceso ni el archivo. Un trabajo que ya terminó se ignora.
    pub fn cancel(&self, job_id: &str) {
        if let Some(job) = &*self.active.lock().unwrap()
            && job.id == job_id
        {
            job.cancel.cancel();
        }
    }

    /// Cancela lo que haya en marcha y espera a que se limpie.
    pub async fn shutdown(&self) {
        let deadline = Instant::now() + Duration::from_secs(6);
        while Instant::now() < deadline {
            match &*self.active.lock().unwrap() {
                Some(job) => job.cancel.cancel(),
                None => return,
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    /// Ruta de un audio de esta sesión. La interfaz nunca maneja rutas.
    pub fn output(&self, output_id: &str) -> Result<PathBuf> {
        let path = self.outputs.lock().unwrap().get(output_id).cloned();
        path.filter(|path| path.is_file()).ok_or_else(|| {
            AppError::new(ErrorCode::OutputUnknown, "Ese audio ya no está disponible")
                .with_hint("Genera el audio de nuevo")
        })
    }

    pub fn output_dir(&self) -> Result<&Path> {
        ensure_dir(&self.output_dir)
    }
}

fn busy() -> AppError {
    AppError::new(ErrorCode::Busy, "Ya hay una síntesis en curso")
}

fn ensure_dir(dir: &Path) -> Result<&Path> {
    std::fs::create_dir_all(dir)
        .map_err(|error| AppError::io("No se pudo crear la carpeta de salida", &error))?;
    Ok(dir)
}

/// Comprueba que lo generado es audio y mide cuánto dura.
async fn probe(path: &Path) -> Result<Duration> {
    let path = path.to_owned();
    let duration = tokio::task::spawn_blocking(move || audio::duration(&path))
        .await
        .map_err(|error| AppError::new(ErrorCode::EngineFailed, error.to_string()))?;
    match duration {
        Ok(duration) if !duration.is_zero() => Ok(duration),
        _ => Err(AppError::new(
            ErrorCode::EngineFailed,
            "El motor terminó, pero el audio no es válido",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_velocidad_se_ajusta_al_rango_y_al_paso() {
        let cases = [
            (0, 50),
            (50, 50),
            (52, 50),
            (53, 55),
            (100, 100),
            (198, 200),
            (999, 200),
        ];
        for (input, expected) in cases {
            assert_eq!(normalize_rate(input), expected);
        }
    }

    #[test]
    fn los_eventos_siguen_el_contrato_de_la_interfaz() {
        let event = SynthEvent::Finished {
            output_id: "1".into(),
            name: "a.mp3".into(),
            duration_ms: 5,
        };
        assert_eq!(
            serde_json::to_value(event).unwrap(),
            serde_json::json!({ "type": "finished", "outputId": "1", "name": "a.mp3", "durationMs": 5 })
        );
        let progress = SynthEvent::Progress(Progress {
            stage: crate::engines::Stage::Synthesizing,
            current: Some(1),
            total: Some(3),
        });
        assert_eq!(
            serde_json::to_value(progress).unwrap(),
            serde_json::json!({ "type": "progress", "stage": "synthesizing", "current": 1, "total": 3 })
        );
        assert_eq!(
            serde_json::to_value(SynthEvent::Cancelled).unwrap(),
            serde_json::json!({ "type": "cancelled" })
        );
    }
}
