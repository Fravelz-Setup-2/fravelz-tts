use tauri::{AppHandle, Manager, Runtime};

use crate::error::Result;
use crate::settings::{Settings, SettingsStore};

#[tauri::command]
pub fn settings_get<R: Runtime>(app: AppHandle<R>) -> Settings {
    app.state::<SettingsStore<R>>().get()
}

/// Devuelve lo que quedó guardado, que puede diferir si algún valor no era válido.
#[tauri::command(async)]
pub fn settings_set<R: Runtime>(app: AppHandle<R>, settings: Settings) -> Result<Settings> {
    app.state::<SettingsStore<R>>().set(settings)
}
