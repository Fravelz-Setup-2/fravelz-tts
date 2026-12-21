//! Decodificación, salto y reproductor, sin emitir sonido.

mod common;

use std::fs::File;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::{SilentOutput, fixture, silent_output};
use fravelz_tts::audio::{AudioEvent, AudioPlayer, OnDeviceError, PlaybackState, duration};
use fravelz_tts::error::ErrorCode;
use rodio::{Decoder, Source};

const FILES: [&str; 2] = ["corto.mp3", "corto.wav"];

fn samples(name: &str, skip: Duration) -> Vec<f32> {
    let mut source = Decoder::try_from(File::open(fixture(name)).unwrap()).unwrap();
    if !skip.is_zero() {
        source.try_seek(skip).unwrap();
    }
    source.collect()
}

#[test]
fn mp3_y_wav_se_decodifican_enteros() {
    for (name, rate) in [("corto.mp3", 24_000), ("corto.wav", 22_050)] {
        let source = Decoder::try_from(File::open(fixture(name)).unwrap()).unwrap();
        assert_eq!(
            (source.sample_rate().get(), source.channels().get()),
            (rate, 1)
        );
        let seconds = source.count() as f64 / f64::from(rate);
        let reported = duration(&fixture(name)).unwrap().as_secs_f64();
        assert!((seconds - 3.96).abs() < 0.1, "{name}: {seconds}");
        assert!(
            (seconds - reported).abs() < 0.1,
            "{name}: {seconds} / {reported}"
        );
    }
}

/// Tras saltar, lo que suena debe ser lo mismo que hay en ese punto del audio
/// completo, no solo durar lo que falta.
#[test]
fn el_salto_cae_en_el_punto_exacto() {
    for (name, rate) in [("corto.mp3", 24_000.0), ("corto.wav", 22_050.0)] {
        let all = samples(name, Duration::ZERO);
        for seconds in [0.5, 1.7, 3.0] {
            let after = samples(name, Duration::from_secs_f64(seconds));
            let expected = (seconds * rate) as usize;
            let window = &after[2_000..6_000];
            // Desfase con menor diferencia en ±60 ms.
            let reach = (rate * 0.06) as usize;
            let best = (expected - reach..expected + reach)
                .min_by(|a, b| {
                    let error = |at: usize| -> f32 {
                        let all = &all[at + 2_000..at + 6_000];
                        all.iter().zip(window).map(|(a, b)| (a - b).powi(2)).sum()
                    };
                    error(*a).total_cmp(&error(*b))
                })
                .unwrap();
            let offset_ms = (best as f64 - expected as f64) / rate * 1_000.0;
            println!("{name} a {seconds} s: desfase {offset_ms:.1} ms");
            assert!(offset_ms.abs() < 50.0, "{name} a {seconds}: {offset_ms} ms");
        }
    }
}

fn player() -> (AudioPlayer, Receiver<AudioEvent>) {
    let (sender, events) = mpsc::channel();
    let player = AudioPlayer::spawn(silent_output(), move |event| drop(sender.send(event)));
    (player, events)
}

fn next_state(events: &Receiver<AudioEvent>) -> PlaybackState {
    loop {
        match events
            .recv_timeout(Duration::from_secs(10))
            .expect("sin eventos")
        {
            AudioEvent::State(state) => return state,
            AudioEvent::Error(error) => panic!("{error}"),
            AudioEvent::Position { .. } => {}
        }
    }
}

fn last_position(events: &Receiver<AudioEvent>) -> Duration {
    let mut last = None;
    while let Ok(event) = events.try_recv() {
        if let AudioEvent::Position { position, .. } = event {
            last = Some(position);
        }
    }
    last.expect("sin posición")
}

#[test]
fn reproduce_informa_de_la_posicion_y_avisa_al_terminar() {
    for name in FILES {
        let (player, events) = player();
        let begun = Instant::now();
        player.play(fixture(name)).unwrap();
        assert_eq!(next_state(&events), PlaybackState::Playing);
        std::thread::sleep(Duration::from_millis(1_100));
        let seen: Vec<_> = events.try_iter().collect();
        assert!(
            (4..=7).contains(&seen.len()),
            "unas cinco por segundo: {}",
            seen.len()
        );
        assert_eq!(next_state(&events), PlaybackState::Ended);
        let elapsed = begun.elapsed().as_secs_f64();
        assert!((3.5..6.0).contains(&elapsed), "{name}: {elapsed}");

        // Reanudar un audio terminado lo repite.
        player.resume().unwrap();
        assert_eq!(next_state(&events), PlaybackState::Playing);
        player.stop().unwrap();
        assert_eq!(next_state(&events), PlaybackState::Stopped);
    }
}

#[test]
fn pausa_salto_y_reanudacion() {
    for name in FILES {
        let (player, events) = player();
        player.play(fixture(name)).unwrap();
        assert_eq!(next_state(&events), PlaybackState::Playing);
        std::thread::sleep(Duration::from_millis(500));
        player.pause().unwrap();
        let paused = last_position(&events);
        assert!(paused > Duration::from_millis(200) && paused < Duration::from_secs(1));
        std::thread::sleep(Duration::from_millis(500));
        assert!(events.try_recv().is_err(), "en pausa no hay avisos");

        // Saltar en pausa no reanuda.
        player.seek(Duration::from_secs(3)).unwrap();
        assert_eq!(last_position(&events), Duration::from_secs(3));
        player.resume().unwrap();
        assert_eq!(next_state(&events), PlaybackState::Playing);
        std::thread::sleep(Duration::from_millis(450));
        assert!(last_position(&events) > Duration::from_millis(3_100));

        // Saltar mientras suena, hacia atrás y hasta el final.
        player.seek(Duration::from_secs(1)).unwrap();
        let position = last_position(&events);
        assert!(position >= Duration::from_secs(1) && position < Duration::from_secs(2));
        player.seek(Duration::from_secs(999)).unwrap();
        assert_eq!(next_state(&events), PlaybackState::Ended);
    }
}

#[test]
fn ordenes_sin_audio_y_archivos_danados() {
    let (player, events) = player();
    player.pause().unwrap();
    player.stop().unwrap();
    assert_eq!(player.resume().unwrap_err().code, ErrorCode::OutputUnknown);
    assert_eq!(
        player.seek(Duration::ZERO).unwrap_err().code,
        ErrorCode::OutputUnknown
    );
    assert_eq!(
        player.play(fixture("slugs.json")).unwrap_err().code,
        ErrorCode::Io
    );
    assert!(events.try_recv().is_err());
    player.play(fixture("corto.wav")).unwrap();
    assert_eq!(next_state(&events), PlaybackState::Playing);
}

#[test]
fn sin_dispositivo_el_error_llega_a_quien_pide_reproducir() {
    let player = AudioPlayer::spawn(Box::new(|_| Err("no hay salida".into())), |_| {});
    let error = player.play(fixture("corto.wav")).unwrap_err();
    assert_eq!(error.code, ErrorCode::AudioDevice);
    assert!(error.message.contains("no hay salida"));
}

#[test]
fn si_el_dispositivo_falla_se_pausa_y_se_puede_seguir_en_otro() {
    let callbacks: Arc<Mutex<Vec<OnDeviceError>>> = Arc::default();
    let opened = Arc::clone(&callbacks);
    let (sender, events) = mpsc::channel();
    let player = AudioPlayer::spawn(
        Box::new(move |on_error| {
            opened.lock().unwrap().push(on_error);
            Ok(Box::new(SilentOutput::start()))
        }),
        move |event| drop(sender.send(event)),
    );
    player.play(fixture("corto.wav")).unwrap();
    std::thread::sleep(Duration::from_millis(500));
    callbacks.lock().unwrap()[0]("desconectado".into());
    std::thread::sleep(Duration::from_millis(100));
    let seen: Vec<_> = events.try_iter().collect();
    assert!(seen.contains(&AudioEvent::State(PlaybackState::Paused)));
    assert!(matches!(seen.last(), Some(AudioEvent::Error(e)) if e.code == ErrorCode::AudioDevice));

    player.resume().unwrap();
    assert_eq!(
        callbacks.lock().unwrap().len(),
        2,
        "se abre otro dispositivo"
    );
    assert!(last_position(&events) > Duration::from_millis(200));
    // Un aviso atrasado del dispositivo anterior ya no cuenta.
    callbacks.lock().unwrap()[0]("tarde".into());
    std::thread::sleep(Duration::from_millis(300));
    assert!(events.try_iter().all(|event| matches!(
        event,
        AudioEvent::Position { .. } | AudioEvent::State(PlaybackState::Playing)
    )));
}
