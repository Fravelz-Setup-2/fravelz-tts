//! Backend de Fravelz TTS. Rust es dueño de rutas, procesos y audio.

pub mod audio;
pub mod chunks;
pub mod commands;
pub mod engines;
pub mod error;
pub mod local;
pub mod naming;
pub mod paths;
pub mod process;
pub mod service;
pub mod settings;
pub mod storage;
pub mod voices;

use std::sync::Arc;

use tauri::webview::{Color, PageLoadEvent};
use tauri::{App, Builder, Manager, RunEvent, Runtime};
use tokio::signal::unix::{SignalKind, signal};

use audio::{AudioPlayer, OpenOutput};
use engines::edge_cli::EdgeCliEngine;
use engines::piper::PiperEngine;
use engines::python::{Model, PythonEngine};
use paths::AppPaths;
use service::{Engines, SynthService};
use settings::{SettingsStore, Theme};

/// Registra plugins y comandos. Las pruebas lo usan con un entorno simulado.
pub fn configure<R: Runtime>(builder: Builder<R>) -> Builder<R> {
    builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_store::Builder::default().build())
        // Nace oculta y se muestra ya cargada, para no enseñar una ventana vacía.
        .on_page_load(|webview, payload| {
            if payload.event() == PageLoadEvent::Finished {
                let _ = webview.window().show();
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::synth::voices_list,
            commands::synth::engines_status,
            commands::synth::synth_start,
            commands::synth::synth_cancel,
            commands::audio::audio_play,
            commands::audio::audio_pause,
            commands::audio::audio_resume,
            commands::audio::audio_stop,
            commands::audio::audio_seek,
            commands::output::output_save_as,
            commands::output::output_open_folder,
            commands::settings::settings_get,
            commands::settings::settings_set,
            commands::local::references_list,
            commands::local::reference_choose,
            commands::local::engine_path_choose,
            commands::local::engine_path_reset,
        ])
}

/// Crea los servicios y los deja como estado de la app.
pub fn setup<R: Runtime>(
    app: &App<R>,
    paths: AppPaths,
    output: OpenOutput,
) -> Result<(), Box<dyn std::error::Error>> {
    let settings = SettingsStore::load(app.handle(), paths.home())?;
    let python = |model| Arc::new(PythonEngine::new(model, settings.local()));
    let service = SynthService::new(
        paths.output_dir().to_owned(),
        Engines {
            online: Arc::new(EdgeCliEngine::new(paths.clone(), settings.edge_cli())),
            offline: Arc::new(PiperEngine::new(paths)),
            kokoro: python(Model::Kokoro),
            chatterbox: python(Model::Chatterbox),
            melo: python(Model::Melo),
        },
    );
    let handle = app.handle().clone();
    let player = AudioPlayer::spawn(output, move |event| commands::audio::emit(&handle, event));
    app.manage(settings);
    app.manage(Arc::new(service));
    app.manage(player);
    Ok(())
}

pub fn run() {
    configure(Builder::default())
        .setup(|app| {
            let paths = AppPaths::from_env().ok_or("no se encontró la carpeta personal")?;
            setup(app, paths, audio::default_output())?;
            paint_background(app);
            exit_on_signals(app);
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("no se pudo iniciar Fravelz TTS")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                let service = app.state::<Arc<SynthService>>().inner().clone();
                tauri::async_runtime::block_on(async move { service.shutdown().await });
            }
        });
}

/// `--fondo` del tema elegido, para que no haya un destello blanco antes del
/// primer pintado.
fn paint_background<R: Runtime>(app: &App<R>) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let dark = match app.state::<SettingsStore<R>>().get().theme {
        Theme::Claro => false,
        Theme::Oscuro => true,
        Theme::Sistema => window
            .theme()
            .is_ok_and(|theme| theme == tauri::Theme::Dark),
    };
    let color = if dark {
        Color(0x05, 0x0a, 0x14, 0xff)
    } else {
        Color(0xf4, 0xf8, 0xfc, 0xff)
    };
    let _ = window.set_background_color(Some(color));
}

/// Al cerrar la sesión o con Ctrl+C también hay que pasar por `RunEvent::Exit`;
/// si no, quedarían el proceso del motor y su archivo temporal.
fn exit_on_signals<R: Runtime>(app: &App<R>) {
    for kind in [
        SignalKind::terminate(),
        SignalKind::interrupt(),
        SignalKind::hangup(),
    ] {
        let app = app.handle().clone();
        tauri::async_runtime::spawn(async move {
            if let Ok(mut stream) = signal(kind) {
                stream.recv().await;
                app.exit(0);
            }
        });
    }
}
