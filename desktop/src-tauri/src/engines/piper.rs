//! Piper: binario local con modelos ONNX. Escribe WAV.

use std::ffi::OsString;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use tokio::process::Command;
use tokio_util::sync::CancellationToken;

use super::{
    BoxFuture, Engine, EngineStatus, Reporter, SynthRequest, has_content, last_line, run_error,
    time_limit,
};
use crate::error::{AppError, ErrorCode, Result};
use crate::paths::{AppPaths, is_executable, script_command};
use crate::process::{self, Output};
use crate::voices::Voice;

pub fn install_hint() -> String {
    format!("Ejecuta: {}", script_command("install-voices.sh"))
}

pub struct PiperEngine {
    paths: AppPaths,
    limit: fn(&str) -> Duration,
}

impl PiperEngine {
    pub fn new(paths: AppPaths) -> Self {
        Self::with_limit(paths, time_limit)
    }

    pub fn with_limit(paths: AppPaths, limit: fn(&str) -> Duration) -> Self {
        Self { paths, limit }
    }

    /// El modelo necesita el `.onnx` y su configuración.
    pub fn model_ready(&self, model: &str) -> bool {
        let onnx = model_path(&self.paths.piper_dir(), model);
        onnx.is_file() && onnx.with_extension("onnx.json").is_file()
    }

    fn binary(&self) -> Result<PathBuf> {
        let binary = self.paths.piper_dir().join("piper");
        if is_executable(&binary) {
            Ok(binary)
        } else {
            Err(missing())
        }
    }
}

fn missing() -> AppError {
    AppError::new(ErrorCode::EngineMissing, "Piper no está instalado").with_hint(install_hint())
}

fn model_path(dir: &Path, model: &str) -> PathBuf {
    dir.join(format!("{model}.onnx"))
}

impl Engine for PiperEngine {
    fn extension(&self) -> &'static str {
        "wav"
    }

    fn check(&self, voice: &Voice) -> Result<()> {
        self.binary()?;
        match voice.piper_model {
            Some(model) if self.model_ready(model) => Ok(()),
            model => Err(AppError::new(
                ErrorCode::ModelMissing,
                format!("Falta el modelo {}", model.unwrap_or(voice.id)),
            )
            .with_hint(install_hint())),
        }
    }

    fn status(&self) -> BoxFuture<'_, EngineStatus> {
        Box::pin(async {
            match self.binary() {
                Ok(_) => EngineStatus::ready(None),
                Err(error) => EngineStatus::missing(error),
            }
        })
    }

    fn synthesize<'a>(
        &'a self,
        request: &'a SynthRequest,
        out: &'a Path,
        cancel: &'a CancellationToken,
        _report: &'a Reporter<'a>,
    ) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            self.check(request.voice)?;
            let binary = self.binary()?;
            let dir = self.paths.piper_dir();
            let model = request.voice.piper_model.unwrap_or_default();

            let mut command = Command::new(binary);
            command
                .arg("--model")
                .arg(model_path(&dir, model))
                .arg("--output_file")
                .arg(out);
            let espeak = dir.join("espeak-ng-data");
            if espeak.is_dir() {
                command.arg("--espeak_data").arg(espeak);
            }
            // Solo para este proceso: sus librerías viven junto al binario.
            command.env("LD_LIBRARY_PATH", library_path(&dir));

            // El guion va entero: con `--output_file`, Piper lee todo stdin
            // antes de sintetizar y no pierde párrafos (fase 0).
            let limit = (self.limit)(&request.text);
            let output = process::run(command, request.text.clone(), limit, cancel)
                .await
                .map_err(|error| run_error(error, "Piper", missing()))?;
            if output.status.success() && has_content(out) {
                return Ok(());
            }
            Err(classify(&output))
        })
    }
}

fn library_path(dir: &Path) -> OsString {
    let mut path = dir.as_os_str().to_owned();
    if let Some(previous) = std::env::var_os("LD_LIBRARY_PATH").filter(|p| !p.is_empty()) {
        path.push(":");
        path.push(previous);
    }
    path
}

fn classify(output: &Output) -> AppError {
    let detail = last_line(output);
    if output
        .stderr
        .contains("error while loading shared libraries")
    {
        return AppError {
            message: "A Piper le falta una librería".into(),
            ..missing()
        };
    }
    let message = match (output.status.signal(), detail) {
        (Some(signal), Some(detail)) => format!("Piper se cerró (señal {signal}): {detail}"),
        (Some(signal), None) => format!("Piper se cerró (señal {signal})"),
        (None, Some(detail)) => format!("Piper falló: {detail}"),
        (None, None) if output.status.success() => "Piper no escribió ningún audio".into(),
        (None, None) => format!(
            "Piper falló (código {})",
            output.status.code().unwrap_or(-1)
        ),
    };
    let error = AppError::new(ErrorCode::EngineFailed, message);
    if output.status.signal().is_some() {
        error.with_hint(format!(
            "El modelo puede estar dañado. Bórralo y vuelve a instalarlo: {}",
            script_command("install-voices.sh")
        ))
    } else {
        error
    }
}
