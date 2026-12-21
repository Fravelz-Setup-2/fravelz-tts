//! Motores de voz. Cada uno escribe un audio completo en la ruta indicada.

pub mod edge_cli;
pub mod piper;
pub mod python;

use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

use crate::error::{AppError, ErrorCode, Result};
use crate::process::{Output, RunError};
use crate::voices::Voice;

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Cómo imita Chatterbox la voz de referencia.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CloneOptions {
    /// Nombre en la carpeta de referencias o la ruta del archivo propio.
    pub reference: String,
    pub exaggeration: f64,
    pub cfg_weight: f64,
    pub temperature: f64,
    pub language: String,
}

/// Idiomas que Chatterbox lee sin paquetes ni descargas adicionales.
pub const CLONE_LANGUAGES: [&str; 14] = [
    "es", "en", "pt", "fr", "it", "de", "nl", "pl", "sv", "da", "no", "fi", "tr", "el",
];

impl Default for CloneOptions {
    /// Los valores de `clonar.py`.
    fn default() -> Self {
        Self {
            reference: crate::local::DEFAULT_REFERENCE.into(),
            exaggeration: 0.55,
            cfg_weight: 0.4,
            temperature: 0.75,
            language: "es".into(),
        }
    }
}

impl CloneOptions {
    /// Ajusta cada valor a su rango. Los mismos límites están en la interfaz.
    pub fn normalized(mut self) -> Self {
        // Dos decimales: así no se arrastran restos como 0.6000000001.
        let fit = |value: f64, min, max| (value.clamp(min, max) * 100.0).round() / 100.0;
        self.exaggeration = fit(self.exaggeration, 0.25, 1.5);
        self.cfg_weight = fit(self.cfg_weight, 0.0, 1.0);
        self.temperature = fit(self.temperature, 0.3, 1.5);
        if !CLONE_LANGUAGES.contains(&self.language.as_str()) {
            self.language = "es".into();
        }
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Stage {
    Loading,
    Synthesizing,
    Saving,
}

/// Avance de un modelo local. Los demás motores no lo comunican.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Progress {
    pub stage: Stage,
    /// Fragmento en curso, desde 1, y cuántos hay.
    pub current: Option<u32>,
    pub total: Option<u32>,
}

pub type Reporter<'a> = dyn Fn(Progress) + Send + Sync + 'a;

#[derive(Debug, Clone)]
pub struct SynthRequest {
    pub text: String,
    pub voice: &'static Voice,
    pub rate_percent: u16,
    pub clone: CloneOptions,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EngineStatus {
    pub available: bool,
    pub version: Option<String>,
    /// Motivo por el que no está disponible.
    pub error: Option<AppError>,
}

impl EngineStatus {
    pub fn ready(version: Option<String>) -> Self {
        Self {
            available: true,
            version,
            error: None,
        }
    }

    pub fn missing(error: AppError) -> Self {
        Self {
            available: false,
            version: None,
            error: Some(error),
        }
    }
}

pub trait Engine: Send + Sync {
    /// Extensión del audio que produce, sin punto.
    fn extension(&self) -> &'static str;

    /// Comprobación barata, previa a arrancar el trabajo.
    fn check(&self, voice: &Voice) -> Result<()>;

    /// Lo mismo para un trabajo concreto, con todo lo que se pueda saber antes.
    fn check_request(&self, request: &SynthRequest) -> Result<()> {
        self.check(request.voice)
    }

    fn status(&self) -> BoxFuture<'_, EngineStatus>;

    /// Escribe el audio en `out`. Puede dejarlo a medias si falla: quien llama
    /// pasa siempre una ruta temporal.
    fn synthesize<'a>(
        &'a self,
        request: &'a SynthRequest,
        out: &'a Path,
        cancel: &'a CancellationToken,
        report: &'a Reporter<'a>,
    ) -> BoxFuture<'a, Result<()>>;
}

/// Los 120 segundos de la app anterior y, para guiones largos, uno más por
/// cada diez caracteres. Piper tardó menos de la mitad de eso en la fase 0.
pub fn time_limit(text: &str) -> Duration {
    Duration::from_secs((text.chars().count() as u64 / 10).max(120))
}

/// Traduce los fallos que no dependen del motor. `missing` describe qué hacer
/// si el ejecutable no arranca.
fn run_error(error: RunError, name: &str, missing: AppError) -> AppError {
    match error {
        RunError::Cancelled => AppError::cancelled(),
        RunError::Timeout => AppError::new(ErrorCode::Timeout, format!("{name} tardó demasiado")),
        RunError::Spawn(error) => AppError {
            message: format!("{}: {error}", missing.message),
            ..missing
        },
        RunError::Wait(error) => AppError::io(&format!("No se pudo esperar a {name}"), &error),
    }
}

/// Última línea de stderr con contenido, acotada para mostrarla.
fn last_line(output: &Output) -> Option<String> {
    let line = output.stderr.lines().rev().find(|l| !l.trim().is_empty())?;
    Some(line.trim().chars().take(300).collect())
}

/// Un motor puede salir con código 0 y dejar el archivo vacío.
fn has_content(path: &Path) -> bool {
    path.metadata().is_ok_and(|meta| meta.len() > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_clonacion_se_ajusta_a_sus_rangos() {
        let defaults = CloneOptions::default();
        assert_eq!(defaults.clone().normalized(), defaults);
        let odd = CloneOptions {
            exaggeration: 9.0,
            cfg_weight: -1.0,
            temperature: 0.600_000_1,
            language: "xx".into(),
            ..defaults
        }
        .normalized();
        assert_eq!(
            (odd.exaggeration, odd.cfg_weight, odd.temperature),
            (1.5, 0.0, 0.6)
        );
        assert_eq!(odd.language, "es");
    }

    #[test]
    fn el_limite_crece_con_el_guion_y_nunca_baja_de_120() {
        assert_eq!(time_limit("hola"), Duration::from_secs(120));
        assert_eq!(time_limit(&"á".repeat(1_200)), Duration::from_secs(120));
        assert_eq!(time_limit(&"á".repeat(10_000)), Duration::from_secs(1_000));
    }
}
