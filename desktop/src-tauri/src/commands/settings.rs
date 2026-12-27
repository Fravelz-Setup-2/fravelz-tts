use tauri::{AppHandle, Manager, Runtime, WebviewWindow};

use crate::error::Result;
use crate::settings::{Settings, SettingsStore, VisibleTheme};
use crate::window;

#[tauri::command]
pub fn settings_get<R: Runtime>(app: AppHandle<R>) -> Settings {
    app.state::<SettingsStore<R>>().get()
}

/// Devuelve lo que quedó guardado, que puede diferir si algún valor no era válido.
#[tauri::command(async)]
pub fn settings_set<R: Runtime>(app: AppHandle<R>, settings: Settings) -> Result<Settings> {
    app.state::<SettingsStore<R>>().set(settings)
}

/// La ventana avisa del tema que se ve, al abrir y cada vez que cambia.
#[tauri::command(async)]
pub fn theme_visible<R: Runtime>(window: WebviewWindow<R>, theme: VisibleTheme) -> Result<()> {
    window::painted(&window, theme);
    window
        .state::<SettingsStore<R>>()
        .remember_visible_theme(theme)
}
