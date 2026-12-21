use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, Runtime, State};

use crate::audio::{AudioEvent, AudioPlayer};
use crate::error::Result;
use crate::service::SynthService;

pub const STATE_EVENT: &str = "audio://state";
pub const POSITION_EVENT: &str = "audio://position";
pub const ERROR_EVENT: &str = "audio://error";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Position {
    position_ms: u64,
    duration_ms: u64,
}

pub fn emit<R: Runtime>(app: &AppHandle<R>, event: AudioEvent) {
    // Solo falla si la ventana ya se cerró.
    let _ = match event {
        AudioEvent::State(state) => app.emit(STATE_EVENT, state),
        AudioEvent::Position { position, duration } => app.emit(
            POSITION_EVENT,
            Position {
                position_ms: position.as_millis() as u64,
                duration_ms: duration.as_millis() as u64,
            },
        ),
        AudioEvent::Error(error) => app.emit(ERROR_EVENT, error),
    };
}

/// Reproducción automática: nadie espera la respuesta, así que el error sale
/// como evento.
pub fn play_output<R: Runtime>(app: &AppHandle<R>, output_id: &str) {
    let played = app
        .state::<Arc<SynthService>>()
        .output(output_id)
        .and_then(|path| app.state::<AudioPlayer>().play(path));
    if let Err(error) = played {
        emit(app, AudioEvent::Error(error));
    }
}

// `async`: abrir el dispositivo puede tardar y no debe parar el hilo principal.

#[tauri::command(async)]
pub fn audio_play(
    service: State<'_, Arc<SynthService>>,
    player: State<'_, AudioPlayer>,
    output_id: String,
) -> Result<()> {
    player.play(service.output(&output_id)?)
}

#[tauri::command(async)]
pub fn audio_pause(player: State<'_, AudioPlayer>) -> Result<()> {
    player.pause()
}

#[tauri::command(async)]
pub fn audio_resume(player: State<'_, AudioPlayer>) -> Result<()> {
    player.resume()
}

#[tauri::command(async)]
pub fn audio_stop(player: State<'_, AudioPlayer>) -> Result<()> {
    player.stop()
}

#[tauri::command(async)]
pub fn audio_seek(player: State<'_, AudioPlayer>, position_ms: u64) -> Result<()> {
    player.seek(Duration::from_millis(position_ms))
}
