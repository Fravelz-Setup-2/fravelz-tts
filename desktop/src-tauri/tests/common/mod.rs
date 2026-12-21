//! Entorno de pruebas: carpeta personal temporal, motores falsos y salida muda.
#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::time::Duration;

use fravelz_tts::audio::{AudioOutput, OpenOutput};
use fravelz_tts::engines::python::{Model, PythonEngine};
use fravelz_tts::engines::{
    CloneOptions, Progress, edge_cli::EdgeCliEngine, piper::PiperEngine, time_limit,
};
use fravelz_tts::local::{LocalConfig, PathKey, SharedConfig};
use fravelz_tts::paths::AppPaths;
use fravelz_tts::service::{Engines, SynthEvent, SynthInput, SynthService};
use rodio::mixer::Mixer;
use tempfile::TempDir;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

pub fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

/// Crea un ejecutable. Lo escribe otro proceso: si lo hiciera este, otro hilo
/// podría heredar el descriptor al lanzar un motor y dar «Text file busy».
pub fn executable(path: &Path, content: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let source = path.with_extension("src");
    fs::write(&source, content).unwrap();
    let status = Command::new("install")
        .arg("-m755")
        .args([&source, path])
        .status();
    assert!(status.unwrap().success());
    fs::remove_file(source).unwrap();
}

pub struct Env {
    pub home: TempDir,
    pub paths: AppPaths,
    pub limit: fn(&str) -> Duration,
    pub config: SharedConfig,
    pub local_limit: fn(Model, &str) -> Duration,
    pub memory: fn() -> Option<u64>,
}

impl Env {
    pub fn new() -> Self {
        let home = tempfile::tempdir().unwrap();
        let paths = AppPaths::new(home.path(), None);
        let config = LocalConfig::new(home.path()).shared();
        Self {
            home,
            paths,
            limit: time_limit,
            config,
            local_limit: Model::time_limit,
            memory: || None,
        }
    }

    pub fn file(&self, name: &str) -> PathBuf {
        self.home.path().join(name)
    }

    /// Guion de shell con `$OUT` (ruta de salida), `$H` (carpeta de la prueba)
    /// y `$FIX` (audios de muestra). `flag` es la opción que precede a la salida.
    fn script(&self, flag: &str, body: &str) -> String {
        format!(
            "#!/bin/bash\nH='{}'\nFIX='{}'\nprintf '%s\\n' \"$@\" > \"$H/args\"\n\
             while [ $# -gt 0 ]; do [ \"$1\" = {flag} ] && OUT=\"$2\"; shift; done\n{body}\n",
            self.home.path().display(),
            fixture("").display(),
        )
    }

    pub fn piper(&self, body: &str) -> &Self {
        let dir = self.paths.piper_dir();
        executable(&dir.join("piper"), &self.script("--output_file", body));
        for model in ["es_ES-davefx-medium", "es_ES-mls_9972-low"] {
            fs::write(dir.join(format!("{model}.onnx")), "x").unwrap();
            fs::write(dir.join(format!("{model}.onnx.json")), "{}").unwrap();
        }
        self
    }

    pub fn edge(&self, body: &str) -> &Self {
        let cli = self.file(".local/share/fravelz-tts/edge-venv/bin/edge-tts");
        executable(&cli, &self.script("--write-media", body));
        self
    }

    /// Entorno de Python falso en la ruta por defecto del motor, y sus pesos.
    /// `body` recibe el trabajo en `$JOB` y la salida en `$OUT`; el paquete
    /// siempre consta como instalado.
    pub fn local(&self, model: Model, body: &str) -> &Self {
        let script = format!(
            "env | grep -E '^(HF|TRANSFORMERS|PYTHON)' | sort > \"$H/entorno\"\n\
             if [ \"${{@: -1}}\" = probe ]; then echo 1.2.3; exit; fi\n\
             IFS= read -r JOB; echo \"$JOB\" > \"$H/trabajo.json\"\n\
             OUT=$(sed -E 's/.*\"out\":\"([^\"]*)\".*/\\1/' <<< \"$JOB\")\n{body}"
        );
        self.python(model, &script)
    }

    /// Los workers de verdad, con el Python del sistema y paquetes de mentira.
    pub fn local_stubs(&self, model: Model) -> &Self {
        // Sin `-I`, que no dejaría usar PYTHONPATH.
        self.python(model, "PYTHONPATH=\"$FIX/stubs\" exec python3 \"${@:2}\"")
    }

    fn python(&self, model: Model, body: &str) -> &Self {
        let key = match model {
            Model::Kokoro => PathKey::KokoroPython,
            Model::Chatterbox => PathKey::ChatterboxPython,
            Model::Melo => PathKey::MeloPython,
        };
        let python = self.config.read().unwrap().path(key);
        executable(
            &python,
            &format!(
                "#!/bin/bash\nH='{}'\nFIX='{}'\n{body}\n",
                self.home.path().display(),
                fixture("").display()
            ),
        );
        fs::write(python.ancestors().nth(2).unwrap().join("pyvenv.cfg"), "").unwrap();
        match model {
            Model::Kokoro => self.weights(
                "hexgrad/Kokoro-82M",
                &["config.json", "kokoro-v1_0.pth", "voices/em_alex.pt"],
            ),
            Model::Chatterbox => {
                let refs = self.config.read().unwrap().path(PathKey::ReferencesDir);
                fs::create_dir_all(&refs).unwrap();
                fs::copy(fixture("corto.wav"), refs.join("ref_clean.wav")).unwrap();
                self.weights(
                    "ResembleAI/chatterbox",
                    &[
                        "ve.pt",
                        "t3_mtl23ls_v2.safetensors",
                        "s3gen.pt",
                        "grapheme_mtl_merged_expanded_v1.json",
                        "Cangjie5_TC.json",
                    ],
                )
            }
            Model::Melo => self
                .weights(
                    "myshell-ai/MeloTTS-Spanish",
                    &["config.json", "checkpoint.pth"],
                )
                .weights("dccuchile/bert-base-spanish-wwm-uncased", &[]),
        }
    }

    /// Modelo falso en la caché de Hugging Face.
    pub fn weights(&self, repo: &str, files: &[&str]) -> &Self {
        let cache = self.config.read().unwrap().path(PathKey::HfCache);
        let model = cache.join(format!("models--{}", repo.replace('/', "--")));
        let snapshot = model.join("snapshots/abc");
        fs::create_dir_all(model.join("refs")).unwrap();
        fs::create_dir_all(snapshot.join("voices")).unwrap();
        fs::write(model.join("refs/main"), "abc").unwrap();
        for file in files {
            fs::write(snapshot.join(file), "x").unwrap();
        }
        self
    }

    pub fn engine(&self, model: Model) -> PythonEngine {
        PythonEngine::with(model, self.config.clone(), self.local_limit, self.memory)
    }

    pub fn service(&self) -> Arc<SynthService> {
        let edge = EdgeCliEngine::with(
            self.paths.clone(),
            Arc::new(RwLock::new(None)),
            None,
            self.limit,
        );
        Arc::new(SynthService::new(
            self.paths.output_dir().to_owned(),
            Engines {
                online: Arc::new(edge),
                offline: Arc::new(PiperEngine::with_limit(self.paths.clone(), self.limit)),
                kokoro: Arc::new(self.engine(Model::Kokoro)),
                chatterbox: Arc::new(self.engine(Model::Chatterbox)),
                melo: Arc::new(self.engine(Model::Melo)),
            },
        ))
    }

    /// Nombres en la carpeta de salida, también los ocultos.
    pub fn outputs(&self) -> Vec<String> {
        let Ok(entries) = fs::read_dir(self.paths.output_dir()) else {
            return Vec::new();
        };
        let mut names: Vec<_> = entries
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    pub fn args(&self) -> Vec<String> {
        let args = fs::read_to_string(self.file("args")).unwrap();
        args.lines().map(Into::into).collect()
    }
}

pub fn input(voice: &str, text: &str) -> SynthInput {
    SynthInput {
        text: text.into(),
        voice_id: voice.into(),
        rate_percent: 100,
        clone: CloneOptions::default(),
    }
}

pub type Events = UnboundedReceiver<SynthEvent>;

pub fn start(
    service: &Arc<SynthService>,
    input: SynthInput,
) -> fravelz_tts::error::Result<(String, Events)> {
    let (sender, receiver) = unbounded_channel();
    let id = service.start(input, move |event| drop(sender.send(event)))?;
    Ok((id, receiver))
}

async fn next(events: &mut Events) -> SynthEvent {
    let event = tokio::time::timeout(Duration::from_secs(30), events.recv()).await;
    event
        .expect("no llegó ningún evento")
        .expect("canal cerrado")
}

/// Evento final, después de comprobar que el primero fue `started`.
pub async fn outcome(id: &str, events: &mut Events) -> SynthEvent {
    let (progress, event) = outcome_with_progress(id, events).await;
    assert_eq!(progress, []);
    event
}

/// Lo mismo para los motores que cuentan su avance.
pub async fn outcome_with_progress(id: &str, events: &mut Events) -> (Vec<Progress>, SynthEvent) {
    assert_eq!(
        next(events).await,
        SynthEvent::Started { job_id: id.into() }
    );
    let mut progress = Vec::new();
    loop {
        match next(events).await {
            SynthEvent::Progress(step) => progress.push(step),
            event => return (progress, event),
        }
    }
}

pub async fn synth(env: &Env, input: SynthInput) -> SynthEvent {
    let (id, mut events) = start(&env.service(), input).unwrap();
    outcome(&id, &mut events).await
}

pub async fn wait_for(what: &str, ready: impl Fn() -> bool) {
    for _ in 0..500 {
        if ready() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("no llegó a ocurrir: {what}");
}

/// Consume las muestras al ritmo de un dispositivo, sin emitir sonido.
pub struct SilentOutput {
    mixer: Mixer,
    open: Arc<AtomicBool>,
}

impl AudioOutput for SilentOutput {
    fn mixer(&self) -> &Mixer {
        &self.mixer
    }
}

impl Drop for SilentOutput {
    fn drop(&mut self) {
        self.open.store(false, Ordering::Relaxed);
    }
}

pub fn silent_output() -> OpenOutput {
    Box::new(|_| Ok(Box::new(SilentOutput::start())))
}

impl SilentOutput {
    pub fn start() -> Self {
        const RATE: u32 = 24_000;
        let (mixer, mut source) =
            rodio::mixer::mixer(1.try_into().unwrap(), RATE.try_into().unwrap());
        let open = Arc::new(AtomicBool::new(true));
        let running = Arc::clone(&open);
        std::thread::spawn(move || {
            while running.load(Ordering::Relaxed) {
                for _ in 0..RATE / 100 {
                    source.next();
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        });
        Self { mixer, open }
    }
}
