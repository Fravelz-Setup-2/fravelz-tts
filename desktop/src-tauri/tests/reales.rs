//! Motores reales. No se ejecutan con `cargo test`: dependen de lo instalado.
//! Los audios van a una carpeta temporal. Cada prueba indica qué necesita.

mod common;

use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use common::{Env, executable, fixture, input, outcome, outcome_with_progress, start, synth};
use fravelz_tts::audio::{self, AudioPlayer};
use fravelz_tts::engines::python::{Model, PythonEngine};
use fravelz_tts::engines::{edge_cli::EdgeCliEngine, piper::PiperEngine};
use fravelz_tts::error::ErrorCode;
use fravelz_tts::local::LocalConfig;
use fravelz_tts::paths::AppPaths;
use fravelz_tts::service::{Engines, SynthEvent, SynthService};
use fravelz_tts::voices::{EngineKind, VOICES};

const GUION: &str = include_str!("../../f0/guion-tres-parrafos.txt");

/// Motores del usuario, en solo lectura, con la salida en `out`.
fn installed(out: &Path) -> Arc<SynthService> {
    let paths = AppPaths::from_env().unwrap();
    let edge = EdgeCliEngine::new(paths.clone(), Arc::new(RwLock::new(None)));
    let config = LocalConfig::new(paths.home()).shared();
    let python = |model| Arc::new(PythonEngine::new(model, config.clone()));
    Arc::new(SynthService::new(
        out.to_owned(),
        Engines {
            online: Arc::new(edge),
            offline: Arc::new(PiperEngine::new(paths)),
            kokoro: python(Model::Kokoro),
            chatterbox: python(Model::Chatterbox),
            melo: python(Model::Melo),
        },
    ))
}

async fn generate(
    service: &Arc<SynthService>,
    voice: &str,
    rate: u16,
    text: &str,
) -> (PathBuf, u64) {
    let mut request = input(voice, text);
    request.rate_percent = rate;
    let (id, mut events) = start(service, request).unwrap();
    match outcome_with_progress(&id, &mut events).await.1 {
        SynthEvent::Finished {
            output_id,
            duration_ms,
            ..
        } => (service.output(&output_id).unwrap(), duration_ms),
        other => panic!("{voice} al {rate} %: {other:?}"),
    }
}

/// Regresión de la fase 0: el guion de varios párrafos sale completo.
#[tokio::test]
#[ignore = "necesita Piper y sus dos modelos"]
async fn piper_lee_los_tres_parrafos() {
    let out = tempfile::tempdir().unwrap();
    let service = installed(out.path());
    for voice in VOICES
        .iter()
        .filter(|voice| voice.engine == EngineKind::Offline)
    {
        let (_, whole) = generate(&service, voice.id, 100, GUION).await;
        let mut parts = 0;
        for paragraph in GUION.split("\n\n") {
            parts += generate(&service, voice.id, 100, paragraph).await.1;
        }
        println!(
            "{}: completo {whole} ms, suma de párrafos {parts} ms",
            voice.id
        );
        assert!(whole * 100 > parts * 80, "faltan párrafos");
    }
}

#[tokio::test]
#[ignore = "necesita Piper y sus dos modelos"]
async fn cancelar_piper_de_verdad() {
    let out = tempfile::tempdir().unwrap();
    let service = installed(out.path());
    let (id, mut events) = start(&service, input("piper-davefx", &GUION.repeat(200))).unwrap();
    tokio::time::sleep(Duration::from_secs(2)).await;
    let begun = Instant::now();
    service.cancel(&id);
    assert_eq!(outcome(&id, &mut events).await, SynthEvent::Cancelled);
    println!("cancelado en {:?}", begun.elapsed());
    assert_eq!(std::fs::read_dir(out.path()).unwrap().count(), 0);
}

/// Una frase con cada modelo local ya instalado. Chatterbox tarda cerca de un
/// minuto y pide unos 7 GB de memoria.
async fn local_model(kind: EngineKind, voice: &str) {
    let out = tempfile::tempdir().unwrap();
    let service = installed(out.path());
    let status = service.engine(kind).status().await;
    assert!(status.available, "{status:?}");
    let begun = Instant::now();
    let (path, duration) = generate(&service, voice, 100, "Hola, esta es una prueba corta.").await;
    println!(
        "{voice} {:?}: {duration} ms de audio en {:?}",
        status.version,
        begun.elapsed()
    );
    assert_eq!(path.extension().unwrap(), "wav");
    assert!((1_000..10_000).contains(&duration), "{duration}");
}

#[tokio::test]
#[ignore = "necesita el entorno de Kokoro"]
async fn kokoro_de_verdad() {
    local_model(EngineKind::Kokoro, "kokoro-em_alex").await;
}

#[tokio::test]
#[ignore = "necesita el entorno de Chatterbox y 7 GB de memoria"]
async fn chatterbox_de_verdad() {
    local_model(EngineKind::Chatterbox, "chatterbox-clon").await;
}

/// La CLI real contra un servidor en 127.0.0.1. No sale a Internet.
fn local_edge(env: &Env, mode: &str) {
    let python = std::env::var("EDGE_PYTHON").expect("EDGE_PYTHON: Python del entorno de edge-tts");
    executable(
        &env.file(".local/share/fravelz-tts/edge-venv/bin/edge-tts"),
        &format!(
            "#!/bin/sh\nexport EDGE_LOCAL_MODE='{mode}' EDGE_LOCAL_MP3='{}' EDGE_LOCAL_SSML='{}'\n\
             exec '{python}' '{}' \"$@\"\n",
            fixture("corto.mp3").display(),
            env.file("ssml").display(),
            fixture("edge_local.py").display(),
        ),
    );
}

#[tokio::test]
#[ignore = "necesita EDGE_PYTHON"]
async fn edge_contra_un_servidor_local() {
    let env = Env::new();
    local_edge(&env, "ok");
    let service = env.service();
    let mut checked = 0;
    for voice in VOICES
        .iter()
        .filter(|voice| voice.engine == EngineKind::Online)
    {
        for (rate, expected) in [(50, "-50%"), (100, "+0%"), (200, "+100%")] {
            let _ = std::fs::remove_file(env.file("ssml"));
            generate(&service, voice.id, rate, GUION).await;
            let ssml = std::fs::read_to_string(env.file("ssml")).unwrap();
            assert!(ssml.contains(&format!("rate='{expected}'")), "{ssml}");
            let (locale, name) = voice.id.rsplit_once('-').unwrap();
            assert!(ssml.contains(&format!("({locale}, {name})")), "{ssml}");
            assert!(ssml.contains("primer párrafo") && ssml.contains("despedida breve"));
            checked += 1;
        }
    }
    assert_eq!(checked, 24);

    for mode in ["403", "sin-audio", "cortar"] {
        local_edge(&env, mode);
        let SynthEvent::Failed { error } = synth(&env, input("es-CO-GonzaloNeural", GUION)).await
        else {
            panic!("{mode} debería fallar")
        };
        assert_eq!(error.code, ErrorCode::EdgeRejected, "{mode}");
    }
    assert_eq!(env.outputs().len(), 24, "los fallos no dejan archivos");
}

/// Verificación manual: envía una frase de prueba al servicio de Microsoft,
/// 24 veces.
#[tokio::test]
#[ignore = "usa el servicio real de Microsoft"]
async fn edge_real_ocho_voces_a_tres_velocidades() {
    let out = tempfile::tempdir().unwrap().keep();
    println!("audios en {}", out.display());
    let service = installed(&out);
    for voice in VOICES
        .iter()
        .filter(|voice| voice.engine == EngineKind::Online)
    {
        let mut durations = Vec::new();
        for rate in [50, 100, 200] {
            let text = format!("Prueba de voz al {rate} por ciento.");
            durations.push(generate(&service, voice.id, rate, &text).await.1);
        }
        println!("{}: {durations:?} ms", voice.id);
        assert!(durations[0] > durations[1] && durations[1] > durations[2]);
    }
}

/// Verificación manual: suena en la salida predeterminada, con un salto.
#[test]
#[ignore = "emite sonido"]
fn se_oye_mp3_y_wav_con_salto() {
    let player = AudioPlayer::spawn(audio::default_output(), |event| println!("{event:?}"));
    for name in ["corto.mp3", "corto.wav"] {
        player.play(fixture(name)).unwrap();
        std::thread::sleep(Duration::from_millis(1_500));
        player.seek(Duration::from_millis(500)).unwrap();
        std::thread::sleep(Duration::from_secs(4));
    }
}
