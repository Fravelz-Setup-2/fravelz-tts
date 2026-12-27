//! Ventana principal: nace oculta, del color del tema, y se muestra ya pintada.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use tauri::webview::Color;
use tauri::{App, Manager, Runtime, WebviewWindow, WebviewWindowBuilder};

use crate::settings::{SettingsStore, Theme, VisibleTheme};

const MAIN: &str = "main";
/// Si la página no llega a cargar, la ventana se muestra igualmente.
const SHOW_LIMIT: Duration = Duration::from_secs(3);

/// Qué falta para mostrar la ventana. Solo se muestra una vez.
#[derive(Default)]
pub struct Reveal {
    loaded: AtomicBool,
    painted: AtomicBool,
    shown: AtomicBool,
}

impl Reveal {
    fn show<R: Runtime>(&self, window: &WebviewWindow<R>) {
        if !self.shown.swap(true, Ordering::SeqCst) {
            let _ = window.show();
        }
    }

    fn show_if_ready<R: Runtime>(&self, window: &WebviewWindow<R>) {
        if self.loaded.load(Ordering::SeqCst) && self.painted.load(Ordering::SeqCst) {
            self.show(window);
        }
    }
}

/// La página terminó de cargar.
pub fn loaded<R: Runtime>(manager: &impl Manager<R>) {
    let Some(window) = manager.get_webview_window(MAIN) else {
        return;
    };
    let reveal = manager.state::<Reveal>();
    reveal.loaded.store(true, Ordering::SeqCst);
    reveal.show_if_ready(&window);
}

/// La página dice qué tema se ve: el fondo nativo lo sigue.
pub fn painted<R: Runtime>(window: &WebviewWindow<R>, theme: VisibleTheme) {
    let _ = window.set_background_color(Some(background(theme)));
    let reveal = window.state::<Reveal>();
    reveal.painted.store(true, Ordering::SeqCst);
    reveal.show_if_ready(window);
}

/// Crea la ventana de `tauri.conf.json` con el color y el tema guardados.
pub fn create<R: Runtime>(app: &App<R>) -> tauri::Result<()> {
    let settings = app.state::<SettingsStore<R>>();
    let theme = settings.get().theme;
    let config = &app.config().app.windows[0];
    let mut builder =
        WebviewWindowBuilder::from_config(app, config)?.initialization_script(sync_script(theme));
    let known = match theme {
        Theme::Claro => Some(VisibleTheme::Claro),
        Theme::Oscuro => Some(VisibleTheme::Oscuro),
        Theme::Sistema => settings.visible_theme(),
    };
    if let Some(theme) = known {
        builder = builder.background_color(background(theme));
    }
    let window = builder.build()?;
    if known.is_none() {
        let theme = match window.theme() {
            Ok(tauri::Theme::Light) => VisibleTheme::Claro,
            _ => VisibleTheme::Oscuro,
        };
        let _ = window.set_background_color(Some(background(theme)));
    }
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(SHOW_LIMIT).await;
        window.state::<Reveal>().show(&window);
    });
    Ok(())
}

/// Copia el tema a `localStorage` antes de que lo lea el guion que pinta sin
/// destello. Solo al abrir: al recargar, la página ya tiene el último.
fn sync_script(theme: Theme) -> String {
    let theme = serde_json::to_string(&theme).unwrap_or_default();
    format!(
        "try {{ if (!sessionStorage.getItem('tema-copiado')) {{ \
         localStorage.setItem('tema', {theme}); sessionStorage.setItem('tema-copiado', '1') }} }} catch {{}}"
    )
}

/// `--fondo` de fravelz-ui en cada tema.
fn background(theme: VisibleTheme) -> Color {
    match theme {
        VisibleTheme::Oscuro => Color(0x05, 0x0a, 0x14, 0xff),
        VisibleTheme::Claro => Color(0xf4, 0xf8, 0xfc, 0xff),
    }
}
