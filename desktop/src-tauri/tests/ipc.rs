//! Comandos a través del IPC de Tauri, con la configuración y los permisos
//! reales de la app y un entorno sin ventana.

mod common;

use std::fs;
use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use common::{Env, fixture, silent_output};
use fravelz_tts::engines::python::Model;
use fravelz_tts::error::ErrorCode;
use fravelz_tts::local::PathKey;
use fravelz_tts::settings::SettingsStore;
use serde_json::{Value, json};
use tauri::test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder};
use tauri::webview::InvokeRequest;
use tauri::{Listener, Manager, WebviewWindow};

fn call(window: &WebviewWindow<MockRuntime>, cmd: &str, body: Value) -> Result<Value, Value> {
    let request = InvokeRequest {
        cmd: cmd.into(),
        callback: tauri::ipc::CallbackFn(0),
        error: tauri::ipc::CallbackFn(1),
        url: "tauri://localhost".parse().unwrap(),
        body: body.into(),
        headers: Default::default(),
        invoke_key: INVOKE_KEY.into(),
    };
    get_ipc_response(window, request).map(|body| body.deserialize().unwrap())
}

/// Una sola prueba: las preferencias dependen de `XDG_DATA_HOME`, que es del
/// proceso entero.
#[test]
fn contrato_de_los_comandos() {
    let env = Env::new();
    env.piper(r#"cat > /dev/null; cp "$FIX/corto.wav" "$OUT""#);
    env.edge("echo edge-tts 7.3.1");
    env.local(Model::Kokoro, "exit 1");
    let data = env.file("datos");
    // SAFETY: es la única prueba de este binario y aún no hay otros hilos que
    // lean el entorno.
    unsafe { std::env::set_var("XDG_DATA_HOME", &data) };
    // Un archivo de preferencias dañado no impide arrancar.
    let settings_file = data.join("com.fravelz.tts/settings.json");
    fs::create_dir_all(settings_file.parent().unwrap()).unwrap();
    fs::write(&settings_file, "{roto").unwrap();

    let app = fravelz_tts::configure(mock_builder())
        .build(tauri::generate_context!())
        .unwrap();
    fravelz_tts::setup(&app, env.paths.clone(), silent_output()).unwrap();
    // La app la crea al arrancar el bucle de eventos, que aquí no corre.
    let config = app.config().app.windows[0].clone();
    let window = tauri::WebviewWindowBuilder::from_config(&app, &config)
        .unwrap()
        .build()
        .unwrap();

    let (sender, events) = mpsc::channel::<(String, Value)>();
    for name in ["audio://state", "audio://position", "audio://error"] {
        let sender = sender.clone();
        app.listen_any(name, move |event| {
            let payload = serde_json::from_str(event.payload()).unwrap();
            let _ = sender.send((name.into(), payload));
        });
    }
    let wait_state = |expected: &str| loop {
        let (name, payload) = events
            .recv_timeout(Duration::from_secs(10))
            .expect(expected);
        match name.as_str() {
            "audio://state" => {
                assert_eq!(payload, expected);
                break;
            }
            "audio://position" => {
                assert!(payload["positionMs"].is_u64() && payload["durationMs"].is_u64());
            }
            _ => panic!("{payload}"),
        }
    };

    // La CSP deja pasar el guion que pone el tema antes de pintar, y ninguno más.
    let page = app.asset_resolver().get("index.html".into()).unwrap();
    let html = String::from_utf8(page.bytes).unwrap();
    assert!(html.contains("dataset.theme"), "{html}");
    match page.csp_header {
        Some(csp) => {
            let scripts = csp
                .split(';')
                .find(|part| part.trim().starts_with("script-src"));
            let scripts = scripts.expect("la CSP limita los guiones");
            assert!(scripts.contains("'sha256-") && !scripts.contains("unsafe-inline"));
        }
        // Sin `custom-protocol` y con `devUrl`, Tauri lee dist/ tal cual, sin CSP.
        // La cabecera se comprueba con `cargo test --features custom-protocol`.
        None => assert!(tauri::is_dev(), "el binario final debe servir la CSP"),
    }

    // Catálogo y estado de los motores.
    let voices = call(&window, "voices_list", json!({})).unwrap();
    assert_eq!(voices.as_array().unwrap().len(), 15);
    assert_eq!(
        voices[8],
        json!({ "id": "piper-davefx", "label": "Offline · Dave (H, ES)", "gender": "H",
                "engine": "offline", "piperModel": "es_ES-davefx-medium", "kokoroVoice": null })
    );
    assert_eq!(
        voices[10],
        json!({ "id": "kokoro-em_alex", "label": "Alex (H, ES)", "gender": "H",
                "engine": "kokoro", "piperModel": null, "kokoroVoice": "em_alex" })
    );
    let status = call(&window, "engines_status", json!({})).unwrap();
    assert_eq!(
        status["online"],
        json!({ "available": true, "version": "7.3.1", "error": null })
    );
    assert_eq!(status["offline"]["available"], true);
    assert_eq!(
        status["models"],
        json!({ "es_ES-davefx-medium": true, "es_ES-mls_9972-low": true })
    );

    // Motores locales: Kokoro falso, Chatterbox sin entorno y MeloTTS con pesos.
    assert_eq!(
        status["kokoro"],
        json!({ "available": true, "version": "1.2.3", "error": null })
    );
    assert_eq!(status["chatterbox"]["error"]["code"], "ENGINE_MISSING");
    assert_eq!(status["melo"]["available"], false);
    let missing = status["missingVoices"].as_object().unwrap();
    assert_eq!(
        missing.keys().collect::<Vec<_>>(),
        ["kokoro-ef_dora", "kokoro-em_santa"]
    );
    let kokoro_path = &status["paths"][0];
    assert_eq!(kokoro_path["key"], "kokoroPython");
    assert_eq!(
        (&kokoro_path["custom"], &kokoro_path["error"]),
        (&json!(false), &Value::Null)
    );
    assert_eq!(status["paths"][4]["key"], "hfCache");

    let hint = status["modelsHint"].as_str().unwrap();
    assert!(hint.starts_with("Ejecuta: bash ") && hint.ends_with("scripts/install-voices.sh"));

    // Preferencias: valores por defecto, corrección y guardado.
    let defaults = call(&window, "settings_get", json!({})).unwrap();
    assert_eq!(
        defaults,
        json!({ "theme": "sistema", "engine": "online", "ratePercent": 100,
                "onlineVoice": "es-CO-GonzaloNeural", "offlineVoice": "piper-davefx",
                "kokoroVoice": "kokoro-em_alex",
                "clone": { "reference": "ref_clean.wav", "exaggeration": 0.55,
                           "cfgWeight": 0.4, "temperature": 0.75, "language": "es" },
                "edgeCliPath": null,
                "enginePaths": { "kokoroPython": null, "chatterboxPython": null,
                                 "meloPython": null, "referencesDir": null, "hfCache": null },
                "customReference": null })
    );
    let mut changed = defaults;
    changed["theme"] = json!("oscuro");
    changed["engine"] = json!("offline");
    changed["ratePercent"] = json!(133);
    changed["edgeCliPath"] = json!("/tmp/otro-programa");
    changed["enginePaths"]["kokoroPython"] = json!("/tmp/otro-programa");
    changed["customReference"] = json!("/etc/passwd");
    changed["clone"]["exaggeration"] = json!(7);
    let saved = call(&window, "settings_set", json!({ "settings": changed })).unwrap();
    assert_eq!(saved["ratePercent"], 135);
    assert_eq!(
        saved["edgeCliPath"],
        Value::Null,
        "la interfaz no elige qué se ejecuta"
    );
    assert_eq!(saved["enginePaths"]["kokoroPython"], Value::Null);
    assert_eq!(saved["customReference"], Value::Null);
    assert_eq!(saved["clone"]["exaggeration"], 1.5);
    assert_eq!(call(&window, "settings_get", json!({})).unwrap(), saved);
    let on_disk: Value =
        serde_json::from_str(&fs::read_to_string(&settings_file).unwrap()).unwrap();
    assert_eq!(on_disk["settings"], saved);

    // El tema que se ve se guarda aparte, sin tocar las preferencias.
    call(&window, "theme_visible", json!({ "theme": "claro" })).unwrap();
    assert!(call(&window, "theme_visible", json!({ "theme": "sistema" })).is_err());
    let on_disk: Value =
        serde_json::from_str(&fs::read_to_string(&settings_file).unwrap()).unwrap();
    assert_eq!(on_disk["temaVisible"], "claro");
    assert_eq!(on_disk["settings"], saved);

    // Rutas: solo Rust las cambia, tras validarlas, y los motores las siguen.
    let store = app.state::<SettingsStore<MockRuntime>>();
    let refused = store.set_path(PathKey::KokoroPython, Some(Path::new("/bin/sh")));
    assert_eq!(refused.unwrap_err().code, ErrorCode::PathInvalid);
    let refs = env.file("mis refs");
    fs::create_dir(&refs).unwrap();
    fs::copy(fixture("corto.wav"), refs.join("yo.wav")).unwrap();
    store.set_path(PathKey::ReferencesDir, Some(&refs)).unwrap();
    store.set_custom_reference(&fixture("corto.wav")).unwrap();
    let ids = |list: Value| -> Vec<Value> {
        let list = list.as_array().unwrap().iter();
        list.map(|reference| reference["id"].clone()).collect()
    };
    let custom = fixture("corto.wav").display().to_string();
    assert_eq!(
        ids(call(&window, "references_list", json!({})).unwrap()),
        [json!("yo.wav"), json!(custom)]
    );
    let settings = call(&window, "settings_get", json!({})).unwrap();
    assert_eq!(settings["clone"]["reference"], json!(custom));
    // Guardar otra preferencia desde la ventana no las pierde.
    let kept = call(&window, "settings_set", json!({ "settings": settings })).unwrap();
    assert_eq!(kept["enginePaths"]["referencesDir"], json!(refs));
    assert_eq!(kept["customReference"], json!(custom));
    let reset = json!({ "key": "referencesDir" });
    let settings = call(&window, "engine_path_reset", reset).unwrap();
    assert_eq!(settings["enginePaths"]["referencesDir"], Value::Null);
    let bad = json!({ "key": "edgeCliPath" });
    assert!(call(&window, "engine_path_reset", bad).is_err());

    // Síntesis: errores previos y reproducción automática al terminar.
    let synth = |voice: &str, text: &str| {
        let input = json!({ "voiceId": voice, "text": text, "ratePercent": 100 });
        call(
            &window,
            "synth_start",
            json!({ "input": input, "events": "__CHANNEL__:7" }),
        )
    };
    assert_eq!(
        synth("piper-davefx", " ").unwrap_err()["code"],
        "EMPTY_TEXT"
    );
    let job = synth("piper-davefx", "hola").unwrap();
    wait_state("playing");
    assert_eq!(env.outputs().len(), 1);
    call(&window, "synth_cancel", json!({ "jobId": job })).unwrap();

    // Reproductor.
    call(&window, "audio_pause", json!({})).unwrap();
    wait_state("paused");
    call(&window, "audio_seek", json!({ "positionMs": 2_000 })).unwrap();
    call(&window, "audio_resume", json!({})).unwrap();
    wait_state("playing");
    call(&window, "audio_stop", json!({})).unwrap();
    wait_state("stopped");
    call(&window, "audio_play", json!({ "outputId": job })).unwrap();
    wait_state("playing");
    wait_state("ended");
    let error = call(&window, "audio_play", json!({ "outputId": "/etc/passwd" })).unwrap_err();
    assert_eq!(error["code"], "OUTPUT_UNKNOWN");
    let error = call(&window, "output_save_as", json!({ "outputId": "99" })).unwrap_err();
    assert_eq!(error["code"], "OUTPUT_UNKNOWN");

    // Los plugins solo se usan desde Rust: la ventana no tiene permiso.
    for cmd in [
        "plugin:opener|open_path",
        "plugin:dialog|save",
        "plugin:store|load",
    ] {
        let denied = call(&window, cmd, json!({ "path": fixture("corto.wav") })).unwrap_err();
        assert!(
            denied.to_string().contains("not allowed"),
            "{cmd}: {denied}"
        );
    }
}
