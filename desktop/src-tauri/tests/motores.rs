//! Motores y servicio con ejecutables falsos que terminan bien, fallan,
//! tardan o llenan stderr.

mod common;

use std::fs;
use std::path::Path;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use common::{Env, executable, input, outcome, start, synth, wait_for};
use fravelz_tts::engines::{Engine, edge_cli::EdgeCliEngine, time_limit};
use fravelz_tts::error::{AppError, ErrorCode};
use fravelz_tts::service::SynthEvent;

const PIPER: &str = "piper-davefx";
const EDGE: &str = "es-CO-GonzaloNeural";
const PIPER_OK: &str = r#"cat > "$H/stdin"; cp "$FIX/corto.wav" "$OUT""#;
const EDGE_OK: &str = r#"cat > "$H/stdin"; cp "$FIX/corto.mp3" "$OUT""#;
/// Deja un parcial, un nieto y los dos PID anotados; luego se queda esperando.
const SLOW: &str =
    r#"echo parcial > "$OUT"; sleep 300 & echo $! > "$H/nieto"; echo $$ > "$H/pid"; wait"#;

fn failure(event: SynthEvent) -> AppError {
    match event {
        SynthEvent::Failed { error } => error,
        other => panic!("se esperaba un fallo: {other:?}"),
    }
}

fn alive(env: &Env, file: &str) -> bool {
    let pid = fs::read_to_string(env.file(file)).unwrap();
    // Un zombi ya terminó; solo falta que lo recoja su padre.
    fs::read_to_string(format!("/proc/{}/stat", pid.trim()))
        .is_ok_and(|stat| !stat.contains(") Z "))
}

async fn assert_clean(env: &Env) {
    wait_for("que mueran los procesos", || {
        !alive(env, "pid") && !alive(env, "nieto")
    })
    .await;
    assert_eq!(env.outputs(), Vec::<String>::new());
}

#[tokio::test]
async fn piper_genera_un_wav_con_el_guion_entero() {
    let env = Env::new();
    env.piper(&format!(r#"echo "$LD_LIBRARY_PATH" > "$H/ld"; {PIPER_OK}"#));
    fs::create_dir(env.paths.piper_dir().join("espeak-ng-data")).unwrap();
    let text = "Primer párrafo.\n\nSegundo párrafo.\n\nTercero.";

    let service = env.service();
    let (id, mut events) = start(&service, input(PIPER, text)).unwrap();
    let SynthEvent::Finished {
        output_id,
        name,
        duration_ms,
    } = outcome(&id, &mut events).await
    else {
        panic!("no terminó")
    };
    assert!(
        name.ends_with("-primer-párrafo-segundo-párrafo-tercero.wav"),
        "{name}"
    );
    assert!((3_900..4_000).contains(&duration_ms), "{duration_ms}");
    assert_eq!(env.outputs(), std::slice::from_ref(&name));
    assert_eq!(
        service.output(&output_id).unwrap(),
        env.paths.output_dir().join(name)
    );

    assert_eq!(fs::read_to_string(env.file("stdin")).unwrap(), text);
    let args = env.args();
    assert!(args.iter().all(|arg| !arg.contains("párrafo")), "{args:?}");
    assert_eq!(args[0], "--model");
    assert!(args[1].ends_with("/piper/es_ES-davefx-medium.onnx"));
    assert_eq!(args[4], "--espeak_data");
    let dir = env.paths.piper_dir().display().to_string();
    assert!(
        fs::read_to_string(env.file("ld"))
            .unwrap()
            .starts_with(&dir)
    );
}

#[tokio::test]
async fn edge_recibe_voz_velocidad_y_guion_por_stdin() {
    let env = Env::new();
    env.edge(EDGE_OK);
    let mut request = input(EDGE, "  Hola, ¿qué tal?\n");
    request.rate_percent = 80;
    let event = synth(&env, request).await;
    let SynthEvent::Finished {
        name, duration_ms, ..
    } = event
    else {
        panic!("{event:?}")
    };
    assert!(name.ends_with("-hola-qué-tal.mp3"), "{name}");
    assert!((3_800..4_200).contains(&duration_ms), "{duration_ms}");
    assert_eq!(
        fs::read_to_string(env.file("stdin")).unwrap(),
        "Hola, ¿qué tal?"
    );
    let args = env.args();
    assert_eq!(
        args[..6],
        [
            "--file",
            "-",
            "--no-progress",
            "--voice",
            EDGE,
            "--rate=-20%"
        ]
    );
}

#[tokio::test]
async fn un_fallo_muestra_el_motivo_y_borra_el_parcial() {
    let env = Env::new();
    env.piper(
        r#"echo a medias > "$OUT"; echo "[info] cargando" >&2; echo "modelo raro" >&2; exit 3"#,
    );
    let error = failure(synth(&env, input(PIPER, "hola")).await);
    assert_eq!(error.code, ErrorCode::EngineFailed);
    assert_eq!(error.message, "Piper falló: modelo raro");
    assert_eq!(env.outputs(), Vec::<String>::new());
}

#[tokio::test]
async fn piper_abortado_sugiere_revisar_el_modelo() {
    let env = Env::new();
    env.piper("kill -ABRT $$");
    let error = failure(synth(&env, input(PIPER, "hola")).await);
    assert_eq!(error.code, ErrorCode::EngineFailed);
    assert!(error.message.contains("señal 6"), "{}", error.message);
    assert!(error.hint.unwrap().contains("modelo"));
}

#[tokio::test]
async fn terminar_bien_sin_audio_valido_tambien_es_un_fallo() {
    for body in ["true", r#": > "$OUT""#, r#"echo "no es audio" > "$OUT""#] {
        let env = Env::new();
        env.piper(body).edge(body);
        for voice in [PIPER, EDGE] {
            let error = failure(synth(&env, input(voice, "hola")).await);
            assert_eq!(error.code, ErrorCode::EngineFailed, "{voice}: {body}");
            assert_eq!(env.outputs(), Vec::<String>::new());
        }
    }
}

#[tokio::test]
async fn llenar_stderr_sin_leer_stdin_no_bloquea() {
    let env = Env::new();
    env.piper(r#"head -c 5000000 /dev/zero | tr '\0' 'e' >&2; cp "$FIX/corto.wav" "$OUT""#);
    let text = "palabra ".repeat(200_000);
    let event = synth(&env, input(PIPER, &text)).await;
    assert!(matches!(event, SynthEvent::Finished { .. }), "{event:?}");
}

#[tokio::test]
async fn un_nieto_que_retiene_stderr_no_bloquea_ni_sobrevive() {
    let env = Env::new();
    env.piper(&format!(
        r#"echo $$ > "$H/pid"; sleep 300 & echo $! > "$H/nieto"; {PIPER_OK}"#
    ));
    let begun = Instant::now();
    let event = synth(&env, input(PIPER, "hola")).await;
    assert!(matches!(event, SynthEvent::Finished { .. }), "{event:?}");
    assert!(begun.elapsed() < Duration::from_secs(5));
    wait_for("que muera el nieto", || !alive(&env, "nieto")).await;
}

#[tokio::test]
async fn cancelar_no_deja_procesos_ni_parciales() {
    for voice in [PIPER, EDGE] {
        let env = Env::new();
        env.piper(SLOW).edge(SLOW);
        let service = env.service();
        let (id, mut events) = start(&service, input(voice, "hola")).unwrap();
        wait_for("que arranque", || env.file("pid").exists()).await;
        assert_eq!(env.outputs().len(), 1, "el parcial debería existir");

        service.cancel("otro");
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(alive(&env, "pid"), "se canceló con el id de otro trabajo");

        service.cancel(&id);
        assert_eq!(outcome(&id, &mut events).await, SynthEvent::Cancelled);
        assert_clean(&env).await;

        // El servicio queda libre enseguida.
        env.piper(PIPER_OK).edge(EDGE_OK);
        let (id, mut events) = start(&service, input(voice, "hola")).unwrap();
        let event = outcome(&id, &mut events).await;
        assert!(matches!(event, SynthEvent::Finished { .. }), "{event:?}");
    }
}

#[tokio::test]
async fn cancelar_mata_a_quien_ignora_sigterm() {
    let env = Env::new();
    env.piper(&format!("trap '' TERM; {SLOW}"));
    let service = env.service();
    let (id, mut events) = start(&service, input(PIPER, "hola")).unwrap();
    wait_for("que arranque", || env.file("pid").exists()).await;
    service.cancel(&id);
    assert_eq!(outcome(&id, &mut events).await, SynthEvent::Cancelled);
    assert_clean(&env).await;
}

#[tokio::test]
async fn pasado_el_limite_se_detiene_y_limpia() {
    let mut env = Env::new();
    env.limit = |_| Duration::from_millis(500);
    env.piper(SLOW).edge(SLOW);
    for voice in [PIPER, EDGE] {
        let error = failure(synth(&env, input(voice, "hola")).await);
        assert_eq!(error.code, ErrorCode::Timeout);
        assert_eq!(
            error.hint.is_some(),
            voice == EDGE,
            "solo edge tiene salida hacia Piper"
        );
        assert_clean(&env).await;
    }
}

#[tokio::test]
async fn cerrar_la_app_termina_el_trabajo_en_curso() {
    let env = Env::new();
    env.piper(SLOW);
    let service = env.service();
    let (id, mut events) = start(&service, input(PIPER, "hola")).unwrap();
    wait_for("que arranque", || env.file("pid").exists()).await;
    service.shutdown().await;
    assert!(!alive(&env, "pid"));
    assert_clean(&env).await;
    assert_eq!(outcome(&id, &mut events).await, SynthEvent::Cancelled);
}

#[tokio::test]
async fn solo_un_trabajo_a_la_vez() {
    let env = Env::new();
    env.piper(SLOW);
    let service = env.service();
    let (id, mut events) = start(&service, input(PIPER, "uno")).unwrap();
    let error = start(&service, input(PIPER, "dos")).unwrap_err();
    assert_eq!(error.code, ErrorCode::Busy);
    service.cancel(&id);
    assert_eq!(outcome(&id, &mut events).await, SynthEvent::Cancelled);
}

#[tokio::test]
async fn dos_audios_en_el_mismo_segundo_no_se_pisan() {
    let env = Env::new();
    env.piper(PIPER_OK);
    let service = env.service();
    for _ in 0..4 {
        let (id, mut events) = start(&service, input(PIPER, "igual")).unwrap();
        let event = outcome(&id, &mut events).await;
        assert!(matches!(event, SynthEvent::Finished { .. }), "{event:?}");
    }
    assert_eq!(env.outputs().len(), 4);
}

#[tokio::test]
async fn lo_que_falta_se_dice_antes_de_empezar() {
    let env = Env::new();
    let code = |env: &Env, voice, text| start(&env.service(), input(voice, text)).unwrap_err().code;
    assert_eq!(code(&env, PIPER, " \n "), ErrorCode::EmptyText);
    assert_eq!(code(&env, "nadie", "hola"), ErrorCode::VoiceUnknown);
    assert_eq!(code(&env, PIPER, "hola"), ErrorCode::EngineMissing);
    assert_eq!(code(&env, EDGE, "hola"), ErrorCode::EngineMissing);

    env.piper(PIPER_OK);
    fs::remove_file(env.paths.piper_dir().join("es_ES-davefx-medium.onnx.json")).unwrap();
    assert_eq!(code(&env, PIPER, "hola"), ErrorCode::ModelMissing);
    assert_eq!(env.outputs(), Vec::<String>::new());
}

#[tokio::test]
async fn un_audio_desconocido_o_borrado_no_se_resuelve() {
    let env = Env::new();
    env.piper(PIPER_OK);
    let service = env.service();
    assert_eq!(
        service.output("../../etc/passwd").unwrap_err().code,
        ErrorCode::OutputUnknown
    );
    let (id, mut events) = start(&service, input(PIPER, "hola")).unwrap();
    outcome(&id, &mut events).await;
    fs::remove_file(service.output(&id).unwrap()).unwrap();
    assert_eq!(
        service.output(&id).unwrap_err().code,
        ErrorCode::OutputUnknown
    );
}

/// Edge falso que termina con una salida de error real.
fn edge_failing(env: &Env, stderr: &str) {
    env.edge(&format!(
        r#": > "$OUT"; cat "$FIX/edge-stderr/{stderr}.txt" >&2; exit 1"#
    ));
}

#[tokio::test]
async fn sin_red_ofrece_piper_segun_este_instalado() {
    let env = Env::new();
    edge_failing(&env, "sin-red");
    let error = failure(synth(&env, input(EDGE, "hola")).await);
    assert_eq!(error.code, ErrorCode::Network);
    assert!(error.hint.unwrap().contains("install-voices.sh"));

    env.piper(PIPER_OK);
    let error = failure(synth(&env, input(EDGE, "hola")).await);
    assert!(error.hint.unwrap().starts_with("Usa el motor local"));
    assert_eq!(env.outputs(), Vec::<String>::new());
}

#[tokio::test]
async fn un_rechazo_conserva_la_pista_de_actualizar() {
    let env = Env::new();
    env.piper(PIPER_OK);
    edge_failing(&env, "rechazo-403");
    let error = failure(synth(&env, input(EDGE, "hola")).await);
    assert_eq!(error.code, ErrorCode::EdgeRejected);
    let hint = error.hint.unwrap();
    assert!(
        hint.contains("motor local") && hint.contains("install-edge.sh"),
        "{hint}"
    );
}

#[tokio::test]
async fn un_entorno_python_roto_se_detecta() {
    let env = Env::new();
    edge_failing(&env, "sin-modulo");
    let error = failure(synth(&env, input(EDGE, "hola")).await);
    assert_eq!(error.code, ErrorCode::EngineMissing);

    // El intérprete al que apunta el entorno ya no existe.
    let cli = env.paths.edge_venv_cli().unwrap();
    executable(&cli, "#!/no/existe/python\n");
    let error = failure(synth(&env, input(EDGE, "hola")).await);
    assert_eq!(error.code, ErrorCode::EngineMissing);
    assert!(error.hint.unwrap().contains("install-edge.sh"));
}

fn edge_engine(env: &Env, configured: Option<&Path>, path: &Path) -> EdgeCliEngine {
    EdgeCliEngine::with(
        env.paths.clone(),
        Arc::new(RwLock::new(configured.map(Into::into))),
        Some(path.as_os_str().to_owned()),
        time_limit,
    )
}

#[tokio::test]
async fn la_cli_se_busca_en_ajustes_entorno_y_path() {
    let env = Env::new();
    let (own, on_path) = (env.file("propia/edge-tts"), env.file("path/edge-tts"));
    let path = on_path.parent().unwrap();
    assert_eq!(
        edge_engine(&env, Some(&own), path).cli().unwrap_err().code,
        ErrorCode::EngineMissing
    );
    executable(&on_path, "#!/bin/sh\necho edge-tts 7.3.1\n");
    assert_eq!(edge_engine(&env, Some(&own), path).cli().unwrap(), on_path);
    env.edge("exit 1");
    let venv = env.paths.edge_venv_cli().unwrap();
    assert_eq!(edge_engine(&env, Some(&own), path).cli().unwrap(), venv);
    executable(&own, "#!/bin/sh\necho edge-tts 7.3.1\n");
    let engine = edge_engine(&env, Some(&own), path);
    assert_eq!(engine.cli().unwrap(), own);

    let status = engine.status().await;
    assert!(status.available);
    assert_eq!(status.version.as_deref(), Some("7.3.1"));
    let broken = edge_engine(&env, None, path).status().await;
    assert!(!broken.available);
    assert_eq!(broken.error.unwrap().code, ErrorCode::EngineMissing);
}
