/// Comandos que la ventana puede invocar. Cada uno genera su permiso
/// `allow-…`, que `capabilities/default.json` concede de forma explícita.
const COMMANDS: &[&str] = &[
    "voices_list",
    "engines_status",
    "synth_start",
    "synth_cancel",
    "audio_play",
    "audio_pause",
    "audio_resume",
    "audio_stop",
    "audio_seek",
    "output_save_as",
    "output_open_folder",
    "settings_get",
    "settings_set",
    "theme_visible",
    "references_list",
    "reference_choose",
    "engine_path_choose",
    "engine_path_reset",
];

fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .expect("no se pudo preparar la compilación de Tauri");
}
