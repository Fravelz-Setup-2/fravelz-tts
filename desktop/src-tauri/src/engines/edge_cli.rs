//! edge-tts: CLI de Python en un entorno propio. Escribe MP3.

use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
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

fn install_hint() -> String {
    format!("Ejecuta: {}", script_command("install-edge.sh"))
}

pub struct EdgeCliEngine {
    paths: AppPaths,
    /// Ruta fijada en los ajustes; tiene prioridad sobre las demás.
    configured: Arc<RwLock<Option<PathBuf>>>,
    /// Valor de `PATH` donde buscar como última opción.
    search_path: Option<std::ffi::OsString>,
    limit: fn(&str) -> Duration,
}

impl EdgeCliEngine {
    pub fn new(paths: AppPaths, configured: Arc<RwLock<Option<PathBuf>>>) -> Self {
        Self::with(paths, configured, std::env::var_os("PATH"), time_limit)
    }

    pub fn with(
        paths: AppPaths,
        configured: Arc<RwLock<Option<PathBuf>>>,
        search_path: Option<std::ffi::OsString>,
        limit: fn(&str) -> Duration,
    ) -> Self {
        Self {
            paths,
            configured,
            search_path,
            limit,
        }
    }

    /// Ajustes, entorno propio y `PATH`, en ese orden.
    pub fn cli(&self) -> Result<PathBuf> {
        let configured = self.configured.read().unwrap().clone();
        configured
            .filter(|cli| is_executable(cli))
            .or_else(|| self.paths.edge_venv_cli())
            .or_else(|| {
                std::env::split_paths(self.search_path.as_ref()?)
                    .map(|dir| dir.join("edge-tts"))
                    .find(|cli| is_executable(cli))
            })
            .ok_or_else(missing)
    }

    fn command(&self) -> Result<Command> {
        let mut command = Command::new(self.cli()?);
        command
            // El guion entra por stdin en UTF-8, sea cual sea la configuración regional.
            .env("PYTHONUTF8", "1")
            // Un entorno Python heredado rompería el de la CLI.
            .env_remove("PYTHONPATH")
            .env_remove("PYTHONHOME");
        Ok(command)
    }
}

fn missing() -> AppError {
    AppError::new(ErrorCode::EngineMissing, "edge-tts no está instalado").with_hint(install_hint())
}

/// 50–200 % (100 es lo normal) al formato de edge: `+0%`, `-20%`.
pub fn rate_arg(percent: u16) -> String {
    format!("{:+}%", i32::from(percent) - 100)
}

impl Engine for EdgeCliEngine {
    fn extension(&self) -> &'static str {
        "mp3"
    }

    fn check(&self, _voice: &Voice) -> Result<()> {
        self.cli().map(|_| ())
    }

    /// Pide la versión a la CLI: así se detecta un entorno roto por una
    /// actualización de Python. No usa la red.
    fn status(&self) -> BoxFuture<'_, EngineStatus> {
        Box::pin(async {
            let mut command = match self.command() {
                Ok(command) => command,
                Err(error) => return EngineStatus::missing(error),
            };
            let output = command
                .arg("--version")
                .stdin(std::process::Stdio::null())
                .kill_on_drop(true)
                .output();
            match tokio::time::timeout(Duration::from_secs(10), output).await {
                Ok(Ok(output)) if output.status.success() => {
                    let text = String::from_utf8_lossy(&output.stdout);
                    EngineStatus::ready(text.split_whitespace().last().map(Into::into))
                }
                _ => EngineStatus::missing(broken()),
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
            let mut command = self.command()?;
            command
                // Por stdin, para que el guion no aparezca en la lista de procesos.
                .args(["--file", "-", "--no-progress", "--voice"])
                .arg(request.voice.id)
                // Con `=`: el signo de «-20%» se leería como otra opción.
                .arg(format!("--rate={}", rate_arg(request.rate_percent)))
                .arg("--write-media")
                .arg(out);
            let limit = (self.limit)(&request.text);
            let output = process::run(command, request.text.clone(), limit, cancel)
                .await
                .map_err(|error| run_error(error, "edge-tts", broken()))?;
            if output.status.success() && has_content(out) {
                return Ok(());
            }
            Err(classify(&output))
        })
    }
}

fn broken() -> AppError {
    AppError::new(
        ErrorCode::EngineMissing,
        "El entorno de edge-tts no funciona",
    )
    .with_hint(format!(
        "Suele pasar al actualizar Python. {}",
        install_hint()
    ))
}

const NETWORK: &[&str] = &[
    "ClientConnectorError",
    "ClientConnectorDNSError",
    "ClientConnectorSSLError",
    "ClientConnectorCertificateError",
    "ClientProxyConnectionError",
    "ClientOSError",
    "ClientConnectionError",
    "ClientConnectionResetError",
    "ConnectionTimeoutError",
    "ServerDisconnectedError",
    "ServerTimeoutError",
    "SocketTimeoutError",
    "WebSocketError",
    "ConnectionResetError",
    "ConnectionRefusedError",
    "BrokenPipeError",
    "TimeoutError",
    "gaierror",
    "Temporary failure in name resolution",
    "Network is unreachable",
];

const REJECTED: &[&str] = &[
    "WSServerHandshakeError",
    "ClientHttpProxyError",
    "ClientResponseError",
    "UnexpectedResponse",
    "UnknownResponse",
    "SkewAdjustmentError",
];

/// Clasifica por la excepción final de Python. Las anteriores de la traza son
/// causas intermedias y llevarían a conclusiones distintas.
fn classify(output: &Output) -> AppError {
    let detail = last_line(output).unwrap_or_default();
    let is = |names: &[&str]| names.iter().any(|name| detail.contains(name));
    // Primero el rechazo: un 403 puede traer en su mensaje texto de conexión.
    if is(&["NoAudioReceived"]) {
        // También es lo que dice la CLI cuando la conexión se corta a medias.
        AppError::new(
            ErrorCode::EdgeRejected,
            "El servicio de voz no devolvió audio",
        )
        .with_hint("Revisa que el guion tenga texto que se pueda leer y vuelve a intentarlo")
    } else if is(REJECTED) {
        // La URL que acompaña al error lleva el token de acceso.
        let detail = detail.split(", url=").next().unwrap_or_default();
        AppError::new(
            ErrorCode::EdgeRejected,
            format!("El servicio de voz rechazó la petición: {detail}"),
        )
        .with_hint(format!(
            "Puede que edge-tts necesite actualizarse: {}",
            script_command("install-edge.sh")
        ))
    } else if is(NETWORK) {
        AppError::new(ErrorCode::Network, "No hay conexión con el servicio de voz")
    } else if is(&["ModuleNotFoundError", "ImportError", "bad interpreter"]) {
        broken()
    } else if is(&["Invalid voice"]) {
        AppError::new(ErrorCode::VoiceUnknown, "edge-tts no reconoce esa voz")
    } else if output.status.success() {
        AppError::new(ErrorCode::EngineFailed, "edge-tts no escribió ningún audio")
    } else {
        let code = output
            .status
            .code()
            .map_or_else(String::new, |code| format!(" (código {code})"));
        AppError::new(
            ErrorCode::EngineFailed,
            format!("edge-tts falló{code}: {detail}"),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::process::ExitStatusExt;

    #[test]
    fn velocidad_en_el_formato_de_edge() {
        let cases = [
            (50, "-50%"),
            (80, "-20%"),
            (100, "+0%"),
            (125, "+25%"),
            (200, "+100%"),
        ];
        for (percent, expected) in cases {
            assert_eq!(rate_arg(percent), expected);
        }
    }

    fn code(stderr: &str, exit: i32) -> ErrorCode {
        classify(&Output {
            status: ExitStatusExt::from_raw(exit << 8),
            stderr: stderr.into(),
        })
        .code
    }

    /// Salidas reales de edge-tts 7.3.1, capturadas en la fase 0.
    #[test]
    fn clasifica_las_salidas_reales_de_la_cli() {
        let cases = [
            (
                include_str!("../../tests/fixtures/edge-stderr/sin-red.txt"),
                ErrorCode::Network,
            ),
            (
                include_str!("../../tests/fixtures/edge-stderr/proxy-cerrado.txt"),
                ErrorCode::Network,
            ),
            (
                include_str!("../../tests/fixtures/edge-stderr/rechazo-403.txt"),
                ErrorCode::EdgeRejected,
            ),
            (
                include_str!("../../tests/fixtures/edge-stderr/sin-audio.txt"),
                ErrorCode::EdgeRejected,
            ),
            (
                include_str!("../../tests/fixtures/edge-stderr/conexion-cortada.txt"),
                ErrorCode::EdgeRejected,
            ),
            (
                include_str!("../../tests/fixtures/edge-stderr/sin-modulo.txt"),
                ErrorCode::EngineMissing,
            ),
            (
                include_str!("../../tests/fixtures/edge-stderr/voz-invalida.txt"),
                ErrorCode::VoiceUnknown,
            ),
        ];
        for (stderr, expected) in cases {
            assert_eq!(code(stderr, 1), expected, "{stderr}");
        }
    }

    #[test]
    fn el_token_de_acceso_no_llega_a_la_interfaz() {
        let error = classify(&Output {
            status: ExitStatusExt::from_raw(1 << 8),
            stderr: include_str!("../../tests/fixtures/edge-stderr/rechazo-403.txt").into(),
        });
        assert!(error.message.contains("403"));
        assert!(!error.message.contains("Sec-MS-GEC"), "{}", error.message);
    }

    #[test]
    fn lo_desconocido_no_se_hace_pasar_por_un_fallo_de_red() {
        assert_eq!(code("RuntimeError: otra cosa", 1), ErrorCode::EngineFailed);
        assert_eq!(code("", 0), ErrorCode::EngineFailed);
    }
}
