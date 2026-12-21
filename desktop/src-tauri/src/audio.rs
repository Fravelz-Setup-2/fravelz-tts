//! Reproductor: un hilo dueño del dispositivo que recibe órdenes por un canal.
//!
//! El salto no usa `Player::try_seek`, que espera al callback del dispositivo
//! y se quedaría colgado si este deja de responder. En su lugar se abre otra
//! vez el archivo ya colocado en la posición pedida.

use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

use rodio::cpal::ErrorKind;
use rodio::mixer::Mixer;
use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, Player, Source};
use serde::Serialize;

use crate::error::{AppError, ErrorCode, Result};

const TICK: Duration = Duration::from_millis(200);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PlaybackState {
    Playing,
    Paused,
    Stopped,
    Ended,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AudioEvent {
    State(PlaybackState),
    Position {
        position: Duration,
        duration: Duration,
    },
    Error(AppError),
}

/// Destino del sonido. En las pruebas se sustituye por uno mudo.
pub trait AudioOutput {
    fn mixer(&self) -> &Mixer;
}

impl AudioOutput for MixerDeviceSink {
    fn mixer(&self) -> &Mixer {
        self.mixer()
    }
}

/// Aviso de que el dispositivo ha dejado de funcionar.
pub type OnDeviceError = Box<dyn Fn(String) + Send>;
/// Abre la salida. Se llama en el hilo de audio en cada reproducción, para
/// seguir el dispositivo predeterminado.
pub type OpenOutput =
    Box<dyn Fn(OnDeviceError) -> std::result::Result<Box<dyn AudioOutput>, String> + Send>;

pub fn default_output() -> OpenOutput {
    Box::new(|on_error| {
        let mut sink = DeviceSinkBuilder::from_default_device()
            .map_err(|error| error.to_string())?
            .with_error_callback(move |error: rodio::cpal::Error| {
                // Los demás avisos no detienen el sonido.
                if matches!(
                    error.kind(),
                    ErrorKind::DeviceNotAvailable
                        | ErrorKind::HostUnavailable
                        | ErrorKind::StreamInvalidated
                ) {
                    on_error(error.to_string());
                }
            })
            .open_stream()
            .map_err(|error| error.to_string())?;
        sink.log_on_drop(false);
        Ok(Box::new(sink))
    })
}

type Reply = Sender<Result<()>>;

enum Order {
    Play(PathBuf, Reply),
    Pause(Reply),
    Resume(Reply),
    Stop(Reply),
    Seek(Duration, Reply),
    DeviceFailed { session: u64, detail: String },
}

#[derive(Clone)]
pub struct AudioPlayer {
    orders: Sender<Order>,
}

impl AudioPlayer {
    pub fn spawn(open: OpenOutput, events: impl Fn(AudioEvent) + Send + 'static) -> Self {
        let (orders, inbox) = mpsc::channel();
        let own_orders = orders.clone();
        std::thread::Builder::new()
            .name("audio".into())
            .spawn(move || {
                Worker {
                    open,
                    events: Box::new(events),
                    orders: own_orders,
                    track: None,
                    offset: Duration::ZERO,
                    active: None,
                    state: PlaybackState::Stopped,
                    session: 0,
                }
                .run(&inbox);
            })
            .expect("no se pudo crear el hilo de audio");
        Self { orders }
    }

    /// Reproduce desde el principio.
    pub fn play(&self, path: PathBuf) -> Result<()> {
        self.send(|reply| Order::Play(path, reply))
    }

    pub fn pause(&self) -> Result<()> {
        self.send(Order::Pause)
    }

    /// Continúa donde se quedó o, si ya había terminado, desde el principio.
    pub fn resume(&self) -> Result<()> {
        self.send(Order::Resume)
    }

    pub fn stop(&self) -> Result<()> {
        self.send(Order::Stop)
    }

    pub fn seek(&self, position: Duration) -> Result<()> {
        self.send(|reply| Order::Seek(position, reply))
    }

    fn send(&self, order: impl FnOnce(Reply) -> Order) -> Result<()> {
        let closed = || AppError::new(ErrorCode::AudioDevice, "El reproductor no responde");
        let (reply, answer) = mpsc::channel();
        self.orders.send(order(reply)).map_err(|_| closed())?;
        answer.recv().map_err(|_| closed())?
    }
}

struct Track {
    path: PathBuf,
    duration: Duration,
}

/// El orden importa: el reproductor se suelta antes que su salida.
struct Active {
    player: Player,
    output: Box<dyn AudioOutput>,
}

struct Worker {
    open: OpenOutput,
    events: Box<dyn Fn(AudioEvent) + Send>,
    orders: Sender<Order>,
    track: Option<Track>,
    /// Posición del audio en la que empezó `active`.
    offset: Duration,
    active: Option<Active>,
    state: PlaybackState,
    /// Distingue los fallos de un dispositivo ya cerrado.
    session: u64,
}

impl Worker {
    fn run(mut self, inbox: &Receiver<Order>) {
        loop {
            let order = if self.state == PlaybackState::Playing {
                match inbox.recv_timeout(TICK) {
                    Ok(order) => Some(order),
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            } else {
                match inbox.recv() {
                    Ok(order) => Some(order),
                    Err(_) => return,
                }
            };
            match order {
                Some(order) => self.handle(order),
                None => self.tick(),
            }
        }
    }

    fn handle(&mut self, order: Order) {
        // Quien pidió la orden puede haberse ido; no es un error.
        match order {
            Order::Play(path, reply) => drop(reply.send(self.play(path))),
            Order::Pause(reply) => drop(reply.send(self.pause())),
            Order::Resume(reply) => drop(reply.send(self.resume())),
            Order::Stop(reply) => drop(reply.send(self.stop())),
            Order::Seek(position, reply) => drop(reply.send(self.seek(position))),
            Order::DeviceFailed { session, detail } if session == self.session => {
                // Conserva la posición: al reanudar se abre otro dispositivo.
                self.offset = self.position();
                self.active = None;
                self.set_state(PlaybackState::Paused);
                (self.events)(AudioEvent::Error(device_error(&detail)));
            }
            Order::DeviceFailed { .. } => {}
        }
    }

    fn tick(&mut self) {
        if self.active.as_ref().is_some_and(|a| a.player.empty()) {
            let duration = self.duration();
            self.active = None;
            self.offset = Duration::ZERO;
            self.emit_position(duration);
            self.set_state(PlaybackState::Ended);
        } else {
            self.emit_position(self.position());
        }
    }

    fn play(&mut self, path: PathBuf) -> Result<()> {
        self.active = None;
        self.offset = Duration::ZERO;
        let started = duration(&path).and_then(|duration| {
            self.track = Some(Track { path, duration });
            self.start(Duration::ZERO)
        });
        if started.is_err() {
            self.set_state(PlaybackState::Stopped);
        }
        started
    }

    fn pause(&mut self) -> Result<()> {
        if self.state == PlaybackState::Playing {
            if let Some(active) = &self.active {
                active.player.pause();
            }
            self.emit_position(self.position());
            self.set_state(PlaybackState::Paused);
        }
        Ok(())
    }

    fn resume(&mut self) -> Result<()> {
        match (&self.active, self.state) {
            (_, PlaybackState::Playing) => Ok(()),
            (Some(active), _) => {
                active.player.play();
                self.set_state(PlaybackState::Playing);
                Ok(())
            }
            (None, _) => self.start(self.offset),
        }
    }

    fn stop(&mut self) -> Result<()> {
        self.active = None;
        self.offset = Duration::ZERO;
        if self.state != PlaybackState::Stopped {
            self.emit_position(Duration::ZERO);
            self.set_state(PlaybackState::Stopped);
        }
        Ok(())
    }

    fn seek(&mut self, position: Duration) -> Result<()> {
        if self.track.is_none() {
            return Err(no_track());
        }
        let position = position.min(self.duration());
        if self.state == PlaybackState::Playing {
            return self.start(position);
        }
        // En pausa o parado solo se anota; `resume` abrirá el audio ahí.
        self.active = None;
        self.offset = position;
        self.emit_position(position);
        self.set_state(PlaybackState::Paused);
        Ok(())
    }

    /// Suena desde `position`, reutilizando la salida si ya está abierta.
    fn start(&mut self, position: Duration) -> Result<()> {
        let track = self.track.as_ref().ok_or_else(no_track)?;
        let mut source = decoder(&track.path)?;
        // Al final del todo no hay nada que saltar: acaba en el primer tick.
        let at_end = position >= track.duration;
        if !position.is_zero() && !at_end {
            source.try_seek(position).map_err(|error| {
                AppError::new(ErrorCode::Io, format!("No se pudo saltar: {error}"))
            })?;
        }
        let output = match self.active.take() {
            Some(active) => active.output,
            None => self.open_device()?,
        };
        let player = Player::connect_new(output.mixer());
        if !at_end {
            player.append(source);
        }
        self.active = Some(Active { player, output });
        self.offset = position;
        self.emit_position(position);
        self.set_state(PlaybackState::Playing);
        Ok(())
    }

    fn open_device(&mut self) -> Result<Box<dyn AudioOutput>> {
        self.session += 1;
        let (orders, session) = (self.orders.clone(), self.session);
        (self.open)(Box::new(move |detail| {
            let _ = orders.send(Order::DeviceFailed { session, detail });
        }))
        .map_err(|detail| device_error(&detail))
    }

    fn duration(&self) -> Duration {
        self.track.as_ref().map_or(Duration::ZERO, |t| t.duration)
    }

    fn position(&self) -> Duration {
        let played = self.active.as_ref().map(|active| active.player.get_pos());
        (self.offset + played.unwrap_or_default()).min(self.duration())
    }

    fn emit_position(&self, position: Duration) {
        (self.events)(AudioEvent::Position {
            position,
            duration: self.duration(),
        });
    }

    fn set_state(&mut self, state: PlaybackState) {
        if self.state != state {
            self.state = state;
            (self.events)(AudioEvent::State(state));
        }
    }
}

fn no_track() -> AppError {
    AppError::new(ErrorCode::OutputUnknown, "No hay ningún audio cargado")
}

fn device_error(detail: &str) -> AppError {
    AppError::new(
        ErrorCode::AudioDevice,
        format!("No se pudo usar la salida de audio: {detail}"),
    )
    .with_hint("Comprueba la salida de sonido del sistema y vuelve a reproducir")
}

type FileDecoder = Decoder<BufReader<File>>;

fn decoder(path: &Path) -> Result<FileDecoder> {
    let file =
        File::open(path).map_err(|error| AppError::io("No se pudo abrir el audio", &error))?;
    Decoder::try_from(file).map_err(|error| {
        AppError::new(ErrorCode::Io, format!("El audio no se puede leer: {error}"))
    })
}

/// Duración de un MP3 o WAV. Si la cabecera no la trae, cuenta las muestras.
pub fn duration(path: &Path) -> Result<Duration> {
    let source = decoder(path)?;
    if let Some(duration) = source.total_duration() {
        return Ok(duration);
    }
    let per_second = u64::from(source.sample_rate().get()) * u64::from(source.channels().get());
    Ok(Duration::from_secs_f64(
        source.count() as f64 / per_second as f64,
    ))
}
