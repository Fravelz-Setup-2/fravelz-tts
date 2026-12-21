//! Kokoro, Chatterbox y MeloTTS sin cargar ningún modelo: unas veces con un
//! Python falso y otras con los workers de verdad y paquetes de mentira.

mod common;

use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};
use std::time::Duration;

use common::{Env, fixture, input, outcome_with_progress, start, wait_for};
use fravelz_tts::engines::python::Model;
use fravelz_tts::engines::{Engine, EngineStatus, Progress, Stage};
use fravelz_tts::error::{AppError, ErrorCode};
use fravelz_tts::local::{PathKey, validate_reference};
use fravelz_tts::service::{SynthEvent, SynthInput};
use serde_json::{Value, json};

const KOKORO: &str = "kokoro-em_alex";
const CLONE: &str = "chatterbox-clon";
const MELO: &str = "melo-es";
const ALL: [(Model, &str); 3] = [
    (Model::Kokoro, KOKORO),
    (Model::Chatterbox, CLONE),
    (Model::Melo, MELO),
];
const COPY: &str = r#"cp "$FIX/corto.wav" "$OUT""#;
const SLOW: &str = r#"echo '{"stage":"loading"}'; echo parcial > "$OUT"
sleep 300 & echo $! > "$H/nieto"; echo $$ > "$H/pid"; wait"#;

async fn synth(env: &Env, input: SynthInput) -> (Vec<Progress>, SynthEvent) {
    let (id, mut events) = start(&env.service(), input).unwrap();
    outcome_with_progress(&id, &mut events).await
}

async fn failure(env: &Env, voice: &str, text: &str) -> AppError {
    match synth(env, input(voice, text)).await.1 {
        SynthEvent::Failed { error } => {
            assert_eq!(env.outputs(), Vec::<String>::new());
            error
        }
        other => panic!("se esperaba un fallo: {other:?}"),
    }
}

/// Error que se da sin llegar a empezar.
fn refused(env: &Env, input: SynthInput) -> AppError {
    start(&env.service(), input).unwrap_err()
}

fn alive(env: &Env, file: &str) -> bool {
    let pid = fs::read_to_string(env.file(file)).unwrap();
    fs::read_to_string(format!("/proc/{}/stat", pid.trim()))
        .is_ok_and(|stat| !stat.contains(") Z "))
}

fn job(env: &Env) -> Value {
    serde_json::from_str(&fs::read_to_string(env.file("trabajo.json")).unwrap()).unwrap()
}

fn step(stage: Stage, part: Option<(u32, u32)>) -> Progress {
    Progress {
        stage,
        current: part.map(|p| p.0),
        total: part.map(|p| p.1),
    }
}

#[tokio::test]
async fn los_workers_escriben_un_wav_y_cuentan_su_avance() {
    for (model, voice) in ALL {
        let env = Env::new();
        env.local_stubs(model);
        // Un segundo de voz por párrafo y el silencio que los separa.
        let text = format!("{}\n\n{}", "uno ".repeat(10), "dos ".repeat(10));
        let (progress, event) = synth(&env, input(voice, &text)).await;
        let SynthEvent::Finished {
            name, duration_ms, ..
        } = event
        else {
            panic!("{voice}: {event:?}")
        };
        assert!(
            name.contains("-uno-uno-") && name.ends_with(".wav"),
            "{name}"
        );
        assert_eq!(duration_ms, 2_350, "{voice}");
        assert_eq!(env.outputs(), [name]);
        assert_eq!(
            progress,
            [
                step(Stage::Loading, None),
                step(Stage::Synthesizing, Some((1, 2))),
                step(Stage::Synthesizing, Some((2, 2))),
                step(Stage::Saving, None),
            ],
            "{voice}"
        );
    }
}

#[tokio::test]
async fn kokoro_recibe_voz_y_velocidad_y_trabaja_sin_red() {
    let env = Env::new();
    env.local(Model::Kokoro, COPY);
    let mut request = input(KOKORO, "Hola.");
    request.rate_percent = 80;
    let (_, event) = synth(&env, request).await;
    assert!(matches!(event, SynthEvent::Finished { .. }), "{event:?}");

    let job = job(&env);
    let model = env.file(".cache/huggingface/hub/models--hexgrad--Kokoro-82M/snapshots/abc");
    assert_eq!(job["model"], json!(model));
    assert_eq!(job["voice"], json!(model.join("voices/em_alex.pt")));
    assert_eq!(job["speed"], 0.8);
    assert_eq!(job["chunks"], json!([{ "text": "Hola.", "pauseMs": 0 }]));
    let env_vars = fs::read_to_string(env.file("entorno")).unwrap();
    for line in ["HF_HUB_OFFLINE=1", "TRANSFORMERS_OFFLINE=1"] {
        assert!(env_vars.lines().any(|l| l == line), "{env_vars}");
    }
    let cache = env.file(".cache/huggingface/hub").display().to_string();
    assert!(env_vars.contains(&format!("HF_HUB_CACHE={cache}\n")));
    assert!(!env_vars.contains("PYTHONPATH"));
}

#[tokio::test]
async fn chatterbox_recibe_la_referencia_y_los_parametros_en_su_rango() {
    let env = Env::new();
    env.local(Model::Chatterbox, COPY);
    let refs = env.config.read().unwrap().path(PathKey::ReferencesDir);
    fs::copy(fixture("corto.wav"), refs.join("otra.wav")).unwrap();
    let mut request = input(CLONE, "Hola.");
    request.clone.reference = "otra.wav".into();
    request.clone.temperature = 99.0;
    request.clone.language = "pt".into();
    let (_, event) = synth(&env, request).await;
    assert!(matches!(event, SynthEvent::Finished { .. }), "{event:?}");
    let sent = job(&env);
    assert_eq!(sent["reference"], json!(refs.join("otra.wav")));
    assert_eq!(
        (
            &sent["exaggeration"],
            &sent["cfgWeight"],
            &sent["temperature"]
        ),
        (&json!(0.55), &json!(0.4), &json!(1.5))
    );
    assert_eq!(sent["language"], "pt");

    // Un archivo de fuera solo vale si se eligió en el diálogo.
    let outside = fixture("corto.wav");
    let mut request = input(CLONE, "Hola.");
    request.clone.reference = outside.display().to_string();
    let error = refused(&env, request.clone());
    assert_eq!(error.code, ErrorCode::ReferenceMissing);
    env.config.write().unwrap().custom_reference = Some(validate_reference(&outside).unwrap());
    let (_, event) = synth(&env, request).await;
    assert!(matches!(event, SynthEvent::Finished { .. }), "{event:?}");
    assert_eq!(job(&env)["reference"], json!(outside));
}

#[tokio::test]
async fn cada_motor_dice_si_esta_disponible_y_por_que_no() {
    let env = Env::new();
    let error = |status: EngineStatus| {
        assert!(!status.available);
        status.error.unwrap()
    };
    for (model, _) in ALL {
        let error = error(env.engine(model).status().await);
        assert_eq!(error.code, ErrorCode::EngineMissing, "{model:?}");
    }
    // El caso real de este equipo: MeloTTS con pesos y sin paquete.
    env.weights(
        "myshell-ai/MeloTTS-Spanish",
        &["config.json", "checkpoint.pth"],
    )
    .weights("dccuchile/bert-base-spanish-wwm-uncased", &[]);
    let melo = error(env.engine(Model::Melo).status().await);
    assert_eq!(
        melo.message,
        "Falta el paquete melo en un entorno local; los pesos sí están en caché"
    );

    for (model, version) in [
        (Model::Kokoro, "0.9.4"),
        (Model::Chatterbox, "0.1.7"),
        (Model::Melo, "0.1.2"),
    ] {
        env.local_stubs(model);
        let status = env.engine(model).status().await;
        assert_eq!(status, EngineStatus::ready(Some(version.into())));
    }

    // Entorno sin el paquete: el Python del sistema no tiene kokoro.
    let python = env.config.read().unwrap().path(PathKey::KokoroPython);
    common::executable(&python, "#!/bin/sh\nexec python3 \"$@\"\n");
    let kokoro = error(env.engine(Model::Kokoro).status().await);
    assert_eq!(kokoro.code, ErrorCode::EngineMissing);

    env.local_stubs(Model::Kokoro);
    let hub = env.file(".cache/huggingface/hub/models--hexgrad--Kokoro-82M");
    fs::remove_file(hub.join("snapshots/abc/kokoro-v1_0.pth")).unwrap();
    let kokoro = error(env.engine(Model::Kokoro).status().await);
    assert_eq!(kokoro.code, ErrorCode::ModelMissing);
    assert!(kokoro.hint.unwrap().contains("no descarga modelos"));
}

#[tokio::test]
async fn lo_que_falta_se_dice_antes_de_empezar() {
    let mut env = Env::new();
    for (_, voice) in ALL {
        let error = refused(&env, input(voice, "hola"));
        assert_eq!(error.code, ErrorCode::EngineMissing);
    }
    env.local(Model::Kokoro, COPY)
        .local(Model::Chatterbox, COPY);
    // Las voces que no están en la caché no se descargan.
    let error = refused(&env, input("kokoro-ef_dora", "hola"));
    assert_eq!(error.code, ErrorCode::ModelMissing);
    assert!(error.hint.unwrap().contains("ef_dora.pt"));

    let refs = env.config.read().unwrap().path(PathKey::ReferencesDir);
    fs::remove_file(refs.join("ref_clean.wav")).unwrap();
    let error = refused(&env, input(CLONE, "hola"));
    assert_eq!(error.code, ErrorCode::ReferenceMissing);
    fs::copy(fixture("corto.wav"), refs.join("ref_clean.wav")).unwrap();

    env.memory = || Some(3 * 1024 * 1024 * 1024);
    let error = refused(&env, input(CLONE, "hola"));
    assert_eq!(error.code, ErrorCode::OutOfMemory);
    assert!(error.hint.unwrap().starts_with("Hay 3.0 GB libres"));
    let (_, event) = synth(&env, input(KOKORO, "hola")).await;
    assert!(matches!(event, SynthEvent::Finished { .. }), "{event:?}");
}

#[tokio::test]
async fn una_ruta_propia_sustituye_a_la_de_por_defecto() {
    let env = Env::new();
    env.local_stubs(Model::Melo);
    let default = env.config.read().unwrap().path(PathKey::MeloPython);
    let (old, new) = (
        default.ancestors().nth(2).unwrap().to_owned(),
        env.file("otro/venv"),
    );
    fs::create_dir_all(new.parent().unwrap()).unwrap();
    fs::rename(old, &new).unwrap();
    let available = async |env: &Env| env.engine(Model::Melo).status().await.available;
    assert!(!available(&env).await);
    let set = |path| {
        let mut config = env.config.write().unwrap();
        config.paths.set(PathKey::MeloPython, path);
    };
    set(Some(new.join("bin/python")));
    assert!(available(&env).await);
    // Un ejecutable cualquiera no sirve, aunque se escriba a mano en el archivo.
    set(Some("/bin/sh".into()));
    assert!(!available(&env).await);
}

#[tokio::test]
async fn cancelar_no_deja_procesos_ni_parciales() {
    for (model, voice) in ALL {
        let env = Env::new();
        env.local(model, SLOW);
        let service = env.service();
        let (id, mut events) = start(&service, input(voice, "hola")).unwrap();
        wait_for("que arranque", || env.file("pid").exists()).await;
        // Con un modelo cargado no se carga otro.
        let error = start(&service, input(KOKORO, "hola")).unwrap_err();
        assert_eq!(error.code, ErrorCode::Busy);
        service.cancel(&id);
        let (progress, event) = outcome_with_progress(&id, &mut events).await;
        assert_eq!(event, SynthEvent::Cancelled);
        assert_eq!(progress, [step(Stage::Loading, None)]);
        wait_for("que mueran los procesos", || {
            !alive(&env, "pid") && !alive(&env, "nieto")
        })
        .await;
        assert_eq!(env.outputs(), Vec::<String>::new());
    }
}

#[tokio::test]
async fn pasado_el_limite_se_detiene() {
    let mut env = Env::new();
    env.local_limit = |_, _| Duration::from_millis(500);
    env.local(Model::Chatterbox, SLOW);
    let error = failure(&env, CLONE, "hola").await;
    assert_eq!(error.code, ErrorCode::Timeout);
    assert!(!alive(&env, "pid"));
}

#[tokio::test]
async fn cada_fallo_del_modelo_tiene_su_explicacion() {
    let env = Env::new();
    env.local_stubs(Model::Kokoro);
    let error = failure(&env, KOKORO, "MEMORIA").await;
    assert_eq!(error.code, ErrorCode::OutOfMemory);
    let error = failure(&env, KOKORO, "¿…?").await;
    assert_eq!(error.code, ErrorCode::EngineFailed);
    assert!(
        error.message.contains("no tiene texto"),
        "{}",
        error.message
    );

    for (body, code) in [
        // Lo que hace el kernel cuando no queda memoria.
        ("kill -KILL $$", ErrorCode::OutOfMemory),
        (
            r#"echo '{"error":"module","message":"ImportError: x"}'; exit 1"#,
            ErrorCode::EngineMissing,
        ),
        ("echo algo raro >&2; exit 3", ErrorCode::EngineFailed),
        ("true", ErrorCode::EngineFailed),
    ] {
        env.local(Model::Kokoro, body);
        assert_eq!(failure(&env, KOKORO, "hola").await.code, code, "{body}");
    }
}

/// Si la app muere sin poder limpiar, stdin se cierra y el worker termina solo.
#[test]
fn el_worker_no_queda_huerfano() {
    let env = Env::new();
    env.local_stubs(Model::Kokoro);
    let worker = |name: &str| {
        fs::read_to_string(format!("{}/workers/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
    };
    let model = env.file(".cache/huggingface/hub/models--hexgrad--Kokoro-82M/snapshots/abc");
    let out = env.file("a.wav");
    let mut child = Command::new("python3")
        .args(["-B", "-u", "-c"])
        .arg(worker("comun.py") + &worker("kokoro_worker.py"))
        .arg("run")
        .env("PYTHONPATH", fixture("stubs"))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let job = json!({ "out": out, "model": model, "voice": model.join("voices/em_alex.pt"),
                      "speed": 1.0, "chunks": [{ "text": "COLGADO", "pauseMs": 0 }] });
    let mut stdin = child.stdin.take().unwrap();
    writeln!(stdin, "{job}").unwrap();
    let wait = |ready: &mut dyn FnMut() -> bool| {
        for _ in 0..500 {
            if ready() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    };
    assert!(wait(&mut || out.exists()));
    assert!(child.try_wait().unwrap().is_none());
    drop(stdin);
    assert!(wait(&mut || child.try_wait().unwrap().is_some()));
    assert!(!out.exists(), "borra su parcial");
}
