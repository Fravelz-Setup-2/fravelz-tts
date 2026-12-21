//! Rutas y referencias de los motores locales. El diálogo lo abre Rust: la
//! ventana dice qué quiere cambiar, nunca por qué ruta.

use std::path::PathBuf;

use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_dialog::{DialogExt, FileDialogBuilder, FilePath};

use crate::error::{AppError, ErrorCode, Result};
use crate::local::{PathKey, Reference};
use crate::settings::{Settings, SettingsStore};

#[tauri::command(async)]
pub fn references_list<R: Runtime>(app: AppHandle<R>) -> Vec<Reference> {
    let config = app.state::<SettingsStore<R>>().local();
    let config = config.read().unwrap().clone();
    config.references()
}

/// Devuelve los ajustes ya cambiados o `null` si se cancela el diálogo.
#[tauri::command]
pub async fn reference_choose<R: Runtime>(app: AppHandle<R>) -> Result<Option<Settings>> {
    let start = {
        let config = app.state::<SettingsStore<R>>().local();
        let config = config.read().unwrap();
        config.path(PathKey::ReferencesDir)
    };
    let dialog =
        dialog(&app, "Elegir audio de referencia", start).add_filter("Audio WAV", &["wav"]);
    let (answer, chosen) = tokio::sync::oneshot::channel();
    dialog.pick_file(move |path| drop(answer.send(path)));
    let Some(path) = resolve(chosen.await.ok().flatten())? else {
        return Ok(None);
    };
    // Medir un audio largo lleva tiempo y no debe ocupar a Tokio.
    tokio::task::spawn_blocking(move || app.state::<SettingsStore<R>>().set_custom_reference(&path))
        .await
        .map_err(|error| AppError::new(ErrorCode::Io, error.to_string()))?
        .map(Some)
}

#[tauri::command]
pub async fn engine_path_choose<R: Runtime>(
    app: AppHandle<R>,
    key: PathKey,
) -> Result<Option<Settings>> {
    let mut start = {
        let config = app.state::<SettingsStore<R>>().local();
        let config = config.read().unwrap();
        config.path(key)
    };
    let title = if key.is_python() {
        // La ruta guardada es `entorno/bin/python`; se elige el entorno.
        start = start.ancestors().nth(2).map(Into::into).unwrap_or_default();
        "Elegir la carpeta del entorno de Python"
    } else {
        "Elegir carpeta"
    };
    let (answer, chosen) = tokio::sync::oneshot::channel();
    dialog(&app, title, start).pick_folder(move |path| drop(answer.send(path)));
    match resolve(chosen.await.ok().flatten())? {
        Some(path) => app
            .state::<SettingsStore<R>>()
            .set_path(key, Some(&path))
            .map(Some),
        None => Ok(None),
    }
}

#[tauri::command(async)]
pub fn engine_path_reset<R: Runtime>(app: AppHandle<R>, key: PathKey) -> Result<Settings> {
    app.state::<SettingsStore<R>>().set_path(key, None)
}

fn dialog<R: Runtime>(app: &AppHandle<R>, title: &str, start: PathBuf) -> FileDialogBuilder<R> {
    let mut dialog = app.dialog().file().set_title(title);
    // Si la carpeta no existe se abre en la más cercana que sí.
    if let Some(dir) = start.ancestors().find(|dir| dir.is_dir()) {
        dialog = dialog.set_directory(dir);
    }
    match app.get_webview_window("main") {
        Some(window) => dialog.set_parent(&window),
        None => dialog,
    }
}

fn resolve(path: Option<FilePath>) -> Result<Option<PathBuf>> {
    path.map(FilePath::into_path)
        .transpose()
        .map_err(|error| AppError::new(ErrorCode::Io, error.to_string()))
}
