use std::sync::Arc;

use tauri::{AppHandle, Manager, Runtime, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

use crate::error::{AppError, ErrorCode, Result};
use crate::service::SynthService;
use crate::storage::copy_audio;

/// Devuelve la ruta elegida o `null` si se cancela el diálogo.
#[tauri::command]
pub async fn output_save_as<R: Runtime>(
    app: AppHandle<R>,
    service: State<'_, Arc<SynthService>>,
    output_id: String,
) -> Result<Option<String>> {
    let source = service.output(&output_id)?;
    let name = source.file_name().unwrap_or_default().to_string_lossy();

    let mut dialog = app
        .dialog()
        .file()
        .set_title("Guardar audio")
        .set_directory(service.output_dir()?)
        .set_file_name(name)
        .add_filter("Audio", &["mp3", "wav"])
        .add_filter("Todos", &["*"]);
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    let (answer, chosen) = tokio::sync::oneshot::channel();
    dialog.save_file(move |path| drop(answer.send(path)));

    let Some(target) = chosen.await.ok().flatten() else {
        return Ok(None);
    };
    let target = target
        .into_path()
        .map_err(|error| AppError::new(ErrorCode::Io, error.to_string()))?;
    let copied = target.clone();
    tokio::task::spawn_blocking(move || copy_audio(&source, &copied))
        .await
        .map_err(|error| AppError::new(ErrorCode::Io, error.to_string()))?
        .map_err(|error| AppError::io("No se pudo guardar la copia", &error))?;
    Ok(Some(target.to_string_lossy().into_owned()))
}

#[tauri::command(async)]
pub fn output_open_folder<R: Runtime>(
    app: AppHandle<R>,
    service: State<'_, Arc<SynthService>>,
) -> Result<()> {
    let dir = service.output_dir()?.to_string_lossy().into_owned();
    app.opener().open_path(&dir, None::<&str>).map_err(|error| {
        AppError::new(
            ErrorCode::Io,
            format!("No se pudo abrir la carpeta: {error}"),
        )
        .with_hint(format!("Ábrela a mano: {dir}"))
    })
}
