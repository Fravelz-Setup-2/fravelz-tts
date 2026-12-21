use std::collections::BTreeMap;
use std::sync::Arc;

use serde::Serialize;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, Runtime, State};

use super::audio::play_output;
use crate::engines::{EngineStatus, piper};
use crate::error::{AppError, Result};
use crate::local::PathStatus;
use crate::service::{SynthEvent, SynthInput, SynthService};
use crate::settings::SettingsStore;
use crate::voices::{EngineKind, VOICES, Voice};

#[tauri::command]
pub fn voices_list() -> &'static [Voice] {
    VOICES
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnginesStatus {
    online: EngineStatus,
    offline: EngineStatus,
    kokoro: EngineStatus,
    chatterbox: EngineStatus,
    melo: EngineStatus,
    /// Modelo de Piper → si está instalado con su configuración.
    models: BTreeMap<&'static str, bool>,
    /// Cómo instalar los modelos que falten.
    models_hint: String,
    /// Voz de Kokoro que no se puede usar → motivo.
    missing_voices: BTreeMap<&'static str, AppError>,
    /// Rutas de los motores locales, para verlas y cambiarlas.
    paths: Vec<PathStatus>,
}

#[tauri::command]
pub async fn engines_status<R: Runtime>(
    app: AppHandle<R>,
    service: State<'_, Arc<SynthService>>,
) -> Result<EnginesStatus> {
    let offline = service.engine(EngineKind::Offline);
    let models = VOICES
        .iter()
        .filter_map(|voice| Some((voice.piper_model?, offline.check(voice).is_ok())))
        .collect();
    let kokoro = service.engine(EngineKind::Kokoro);
    let missing_voices = VOICES
        .iter()
        .filter(|voice| voice.engine == EngineKind::Kokoro)
        .filter_map(|voice| Some((voice.id, kokoro.check(voice).err()?)))
        .collect();
    let (online, offline, kokoro, chatterbox, melo) = tokio::join!(
        service.engine(EngineKind::Online).status(),
        offline.status(),
        kokoro.status(),
        service.engine(EngineKind::Chatterbox).status(),
        service.engine(EngineKind::Melo).status(),
    );
    let paths = {
        let config = app.state::<SettingsStore<R>>().local();
        let config = config.read().unwrap();
        config.status()
    };
    Ok(EnginesStatus {
        online,
        offline,
        kokoro,
        chatterbox,
        melo,
        models,
        models_hint: piper::install_hint(),
        missing_voices,
        paths,
    })
}

/// Arranca la síntesis. Al terminar reproduce el audio, como la app anterior.
#[tauri::command]
pub async fn synth_start<R: Runtime>(
    app: AppHandle<R>,
    service: State<'_, Arc<SynthService>>,
    input: SynthInput,
    events: Channel<SynthEvent>,
) -> Result<String> {
    service.start(input, move |event| {
        let finished = match &event {
            SynthEvent::Finished { output_id, .. } => Some(output_id.clone()),
            _ => None,
        };
        // Si la ventana se cerró no hay a quién avisar.
        let _ = events.send(event);
        if let Some(output_id) = finished {
            let app = app.clone();
            tokio::task::spawn_blocking(move || play_output(&app, &output_id));
        }
    })
}

#[tauri::command]
pub fn synth_cancel(service: State<'_, Arc<SynthService>>, job_id: String) {
    service.cancel(&job_id);
}
