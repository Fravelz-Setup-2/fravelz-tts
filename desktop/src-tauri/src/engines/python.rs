//! Modelos locales de Python: Kokoro, Chatterbox y MeloTTS. Se usan los
//! entornos y los pesos que ya hay en el equipo, siempre sin red. Escriben WAV.

use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Mutex;
use std::time::Duration;

use serde::Deserialize;
use serde_json::{Value, json};
use tokio::process::Command;
use tokio_util::sync::CancellationToken;

use super::{
    BoxFuture, Engine, EngineStatus, Progress, Reporter, SynthRequest, has_content, last_line,
    run_error,
};
use crate::chunks;
use crate::error::{AppError, ErrorCode, Result};
use crate::local::{LocalConfig, PathKey, SharedConfig};
use crate::process::{self, Output};
use crate::voices::Voice;

const GB: u64 = 1024 * 1024 * 1024;
const SPANISH_BERT: &str = "dccuchile/bert-base-spanish-wwm-uncased";
const PATHS_HINT: &str = "Revisa la ruta en «Rutas de los motores…»";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Model {
    Kokoro,
    Chatterbox,
    Melo,
}

struct Spec {
    name: &'static str,
    package: &'static str,
    python: PathKey,
    repo: &'static str,
    /// Archivos sin los que el modelo no carga.
    files: &'static [&'static str],
    /// Memoria libre mínima. Con estos modelos en CPU se midieron picos de
    /// 1,7 GB (Kokoro) y 6,9 GB (Chatterbox, con los pesos mapeados del disco).
    memory: u64,
    /// El worker va dentro del binario: no hay archivo que instalar ni cambiar.
    code: &'static str,
}

macro_rules! worker {
    ($name:literal) => {
        concat!(
            include_str!("../../workers/comun.py"),
            include_str!(concat!("../../workers/", $name))
        )
    };
}

const KOKORO: Spec = Spec {
    name: "Kokoro",
    package: "kokoro",
    python: PathKey::KokoroPython,
    repo: "hexgrad/Kokoro-82M",
    files: &["config.json", "kokoro-v1_0.pth"],
    memory: 2 * GB,
    code: worker!("kokoro_worker.py"),
};
const CHATTERBOX: Spec = Spec {
    name: "Chatterbox",
    package: "chatterbox",
    python: PathKey::ChatterboxPython,
    repo: "ResembleAI/chatterbox",
    files: &[
        "ve.pt",
        "t3_mtl23ls_v2.safetensors",
        "s3gen.pt",
        "grapheme_mtl_merged_expanded_v1.json",
        "Cangjie5_TC.json",
    ],
    memory: 6 * GB,
    code: worker!("chatterbox_worker.py"),
};
const MELO: Spec = Spec {
    name: "MeloTTS",
    package: "melo",
    python: PathKey::MeloPython,
    repo: "myshell-ai/MeloTTS-Spanish",
    files: &["config.json", "checkpoint.pth"],
    memory: 3 * GB,
    code: worker!("melo_worker.py"),
};

impl Model {
    fn spec(self) -> &'static Spec {
        match self {
            Self::Kokoro => &KOKORO,
            Self::Chatterbox => &CHATTERBOX,
            Self::Melo => &MELO,
        }
    }

    /// Límite total, con la carga del modelo. En la CPU de este equipo Kokoro
    /// tarda 0,02 s por carácter y Chatterbox 0,6 s: queda margen de sobra
    /// para un equipo ocupado, y siempre se puede cancelar.
    pub fn time_limit(self, text: &str) -> Duration {
        let chars = text.chars().count() as u64;
        Duration::from_secs(match self {
            Self::Kokoro => 300 + chars / 5,
            Self::Chatterbox => 900 + chars * 3,
            Self::Melo => 600 + chars / 2,
        })
    }
}

pub struct PythonEngine {
    model: Model,
    config: SharedConfig,
    limit: fn(Model, &str) -> Duration,
    /// Memoria disponible en bytes, si se puede saber.
    memory: fn() -> Option<u64>,
}

/// Aviso del worker, una línea JSON por cada uno.
#[derive(Deserialize)]
#[serde(untagged)]
enum Message {
    Progress(Progress),
    Error { error: String, message: String },
}

impl PythonEngine {
    pub fn new(model: Model, config: SharedConfig) -> Self {
        Self::with(model, config, Model::time_limit, available_memory)
    }

    pub fn with(
        model: Model,
        config: SharedConfig,
        limit: fn(Model, &str) -> Duration,
        memory: fn() -> Option<u64>,
    ) -> Self {
        Self {
            model,
            config,
            limit,
            memory,
        }
    }

    fn config(&self) -> LocalConfig {
        self.config.read().unwrap().clone()
    }

    fn python(&self, config: &LocalConfig) -> Result<PathBuf> {
        config
            .checked(self.model.spec().python)
            .map_err(|_| self.missing(config))
    }

    /// Falta el entorno o el paquete.
    fn missing(&self, config: &LocalConfig) -> AppError {
        let spec = self.model.spec();
        if self.model == Model::Melo {
            let weights = match self.snapshot(config) {
                Ok(_) => "los pesos sí están en caché",
                Err(_) => "tampoco están los pesos",
            };
            return AppError::new(
                ErrorCode::EngineMissing,
                format!("Falta el paquete melo en un entorno local; {weights}"),
            )
            .with_hint("Cuando exista ese entorno, elígelo en «Rutas de los motores…»");
        }
        AppError::new(
            ErrorCode::EngineMissing,
            format!("Falta el entorno de {}", spec.name),
        )
        .with_hint(format!(
            "Se busca el paquete {} en {}. {PATHS_HINT}",
            spec.package,
            config.path(spec.python).display()
        ))
    }

    fn snapshot(&self, config: &LocalConfig) -> Result<PathBuf> {
        let spec = self.model.spec();
        let complete = |dir: &PathBuf| spec.files.iter().all(|file| dir.join(file).is_file());
        // MeloTTS necesita además el modelo de lenguaje para el español.
        let language = self.model != Model::Melo || config.snapshot(SPANISH_BERT).is_some();
        config
            .snapshot(spec.repo)
            .filter(|dir| complete(dir) && language)
            .ok_or_else(|| {
                AppError::new(
                    ErrorCode::ModelMissing,
                    format!("Falta el modelo de {}", spec.name),
                )
                .with_hint(format!(
                    "La app no descarga modelos. Se busca {} en {}. {PATHS_HINT}",
                    spec.repo,
                    config.path(PathKey::HfCache).display()
                ))
            })
    }

    fn voice_file(&self, config: &LocalConfig, voice: &Voice) -> Result<Option<PathBuf>> {
        let Some(name) = voice.kokoro_voice else {
            return Ok(None);
        };
        let file = self
            .snapshot(config)?
            .join("voices")
            .join(format!("{name}.pt"));
        if file.is_file() {
            return Ok(Some(file));
        }
        Err(
            AppError::new(ErrorCode::ModelMissing, "Esta voz no está descargada").with_hint(
                format!("Falta {name}.pt en la caché y la app no lo descarga"),
            ),
        )
    }

    fn command(&self, python: &Path, config: &LocalConfig, mode: &str) -> Command {
        let mut command = Command::new(python);
        command
            // Aislado: ni variables PYTHON*, ni la carpeta actual, ni .pyc nuevos.
            .args(["-I", "-B", "-u", "-X", "utf8", "-c"])
            .args([self.model.spec().code, mode])
            .env("HF_HUB_OFFLINE", "1")
            .env("TRANSFORMERS_OFFLINE", "1")
            .env("HF_HUB_DISABLE_TELEMETRY", "1")
            .env("HF_HUB_CACHE", config.path(PathKey::HfCache))
            .env_remove("TRANSFORMERS_CACHE")
            .env_remove("PYTHONPATH")
            .env_remove("PYTHONHOME");
        command
    }

    fn check_memory(&self) -> Result<()> {
        let spec = self.model.spec();
        match (self.memory)() {
            Some(free) if free < spec.memory => Err(out_of_memory(
                spec,
                &format!(
                    "Hay {:.1} GB libres y hacen falta unos {}",
                    free as f64 / GB as f64,
                    spec.memory / GB
                ),
            )),
            _ => Ok(()),
        }
    }

    fn job(&self, request: &SynthRequest, config: &LocalConfig, out: &Path) -> Result<Value> {
        let mut job = json!({
            "out": out,
            "model": self.snapshot(config)?,
            "chunks": chunks::split(&request.text, chunks::MAX_CHARS),
        });
        if self.model == Model::Chatterbox {
            let clone = &request.clone;
            job["reference"] = json!(config.reference(&clone.reference)?);
            job["exaggeration"] = json!(clone.exaggeration);
            job["cfgWeight"] = json!(clone.cfg_weight);
            job["temperature"] = json!(clone.temperature);
            job["language"] = json!(clone.language);
        } else {
            job["voice"] = json!(self.voice_file(config, request.voice)?);
            job["speed"] = json!(f64::from(request.rate_percent) / 100.0);
        }
        Ok(job)
    }

    fn classify(&self, output: &Output, error: Option<(String, String)>) -> AppError {
        let spec = self.model.spec();
        let failed = |detail: &str| {
            AppError::new(
                ErrorCode::EngineFailed,
                format!("{} falló: {detail}", spec.name),
            )
        };
        match error {
            Some((kind, detail)) => match kind.as_str() {
                "memory" => out_of_memory(spec, &detail),
                "module" => AppError {
                    message: format!("El entorno de {} no funciona: {detail}", spec.name),
                    ..self.missing(&self.config())
                },
                _ => failed(&detail),
            },
            // Casi siempre es el kernel, que se queda sin memoria.
            None if output.status.signal() == Some(9) => {
                out_of_memory(spec, "El sistema cerró el proceso")
            }
            None if output.status.success() => failed("no escribió ningún audio"),
            None => failed(&last_line(output).unwrap_or_else(|| "sin más detalles".into())),
        }
    }
}

fn out_of_memory(spec: &Spec, detail: &str) -> AppError {
    let detail: String = detail.chars().take(300).collect();
    AppError::new(
        ErrorCode::OutOfMemory,
        format!("No hay memoria suficiente para {}", spec.name),
    )
    .with_hint(format!(
        "{detail}. Cierra otros programas y vuelve a probar"
    ))
}

/// `MemAvailable`: lo que se puede usar sin recurrir al intercambio.
fn available_memory() -> Option<u64> {
    let info = std::fs::read_to_string("/proc/meminfo").ok()?;
    let line = info
        .lines()
        .find_map(|line| line.strip_prefix("MemAvailable:"))?;
    let kilobytes: u64 = line.trim().strip_suffix("kB")?.trim().parse().ok()?;
    Some(kilobytes * 1024)
}

impl Engine for PythonEngine {
    fn extension(&self) -> &'static str {
        "wav"
    }

    fn check(&self, voice: &Voice) -> Result<()> {
        let config = self.config();
        self.python(&config)?;
        self.snapshot(&config)?;
        self.voice_file(&config, voice).map(|_| ())
    }

    fn check_request(&self, request: &SynthRequest) -> Result<()> {
        self.check(request.voice)?;
        if self.model == Model::Chatterbox {
            self.config().reference(&request.clone.reference)?;
        }
        self.check_memory()
    }

    /// Pregunta al entorno si tiene el paquete, sin importarlo: cargar torch
    /// tardaría varios segundos.
    fn status(&self) -> BoxFuture<'_, EngineStatus> {
        Box::pin(async {
            let config = self.config();
            let python = match self.python(&config) {
                Ok(python) => python,
                Err(error) => return EngineStatus::missing(error),
            };
            let probe = self
                .command(&python, &config, "probe")
                .stdin(Stdio::null())
                .kill_on_drop(true)
                .output();
            let version = match tokio::time::timeout(Duration::from_secs(10), probe).await {
                Ok(Ok(output)) if output.status.success() => {
                    String::from_utf8_lossy(&output.stdout).trim().to_owned()
                }
                _ => return EngineStatus::missing(self.missing(&config)),
            };
            match self.snapshot(&config) {
                Ok(_) => EngineStatus::ready(Some(version)),
                Err(error) => EngineStatus::missing(error),
            }
        })
    }

    fn synthesize<'a>(
        &'a self,
        request: &'a SynthRequest,
        out: &'a Path,
        cancel: &'a CancellationToken,
        report: &'a Reporter<'a>,
    ) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            let config = self.config();
            let python = self.python(&config)?;
            let job = self.job(request, &config, out)?;
            let command = self.command(&python, &config, "run");

            let error = Mutex::new(None);
            let on_line = |line: &str| match serde_json::from_str(line) {
                Ok(Message::Progress(progress)) => report(progress),
                Ok(Message::Error {
                    error: kind,
                    message,
                }) => {
                    *error.lock().unwrap() = Some((kind, message));
                }
                Err(_) => {}
            };
            let limit = (self.limit)(self.model, &request.text);
            // El guion entra por stdin: no aparece en la lista de procesos.
            let output = process::run_watched(command, format!("{job}\n"), limit, cancel, &on_line)
                .await
                .map_err(|error| run_error(error, self.model.spec().name, self.missing(&config)))?;
            if output.status.success() && has_content(out) {
                return Ok(());
            }
            Err(self.classify(&output, error.into_inner().unwrap()))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chatterbox_tiene_mucho_mas_margen_que_los_demas() {
        let text = "a".repeat(1_000);
        let limit = |model: Model| model.time_limit(&text).as_secs();
        assert_eq!(limit(Model::Chatterbox), 3_900);
        assert_eq!(limit(Model::Kokoro), 500);
        assert_eq!(limit(Model::Melo), 1_100);
    }

    #[test]
    fn los_avisos_del_worker_se_entienden() {
        let progress = r#"{"stage":"synthesizing","current":2,"total":5}"#;
        assert!(matches!(
            serde_json::from_str(progress).unwrap(),
            Message::Progress(Progress {
                current: Some(2),
                total: Some(5),
                ..
            })
        ));
        let error = r#"{"error":"memory","message":"x"}"#;
        assert!(matches!(
            serde_json::from_str(error).unwrap(),
            Message::Error { .. }
        ));
        assert!(serde_json::from_str::<Message>("WARNING: hola").is_err());
    }

    #[test]
    fn lee_la_memoria_del_sistema() {
        assert!(available_memory().unwrap() > 0);
    }
}
