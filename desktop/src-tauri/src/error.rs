//! Forma común de los errores que llegan a la interfaz: `{ code, message, hint }`.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    EmptyText,
    VoiceUnknown,
    EngineMissing,
    ModelMissing,
    /// El motor arrancó, pero terminó mal por una causa propia.
    EngineFailed,
    Network,
    EdgeRejected,
    Timeout,
    Cancelled,
    /// Ya hay una síntesis en curso.
    Busy,
    /// El audio pedido no es de esta sesión o ya no está en disco.
    OutputUnknown,
    AudioDevice,
    /// El audio que hay que imitar no existe o no se puede leer.
    ReferenceMissing,
    OutOfMemory,
    /// Una ruta de los ajustes no es lo que debería.
    PathInvalid,
    Io,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AppError {
    pub code: ErrorCode,
    pub message: String,
    pub hint: Option<String>,
}

pub type Result<T> = std::result::Result<T, AppError>;

impl AppError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            hint: None,
        }
    }

    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    pub fn cancelled() -> Self {
        Self::new(ErrorCode::Cancelled, "Síntesis cancelada")
    }

    pub fn io(context: &str, error: &std::io::Error) -> Self {
        Self::new(ErrorCode::Io, format!("{context}: {error}"))
    }
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for AppError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn se_serializa_con_el_contrato_de_la_interfaz() {
        let error = AppError::new(ErrorCode::EdgeRejected, "m").with_hint("h");
        assert_eq!(
            serde_json::to_value(error).unwrap(),
            serde_json::json!({ "code": "EDGE_REJECTED", "message": "m", "hint": "h" })
        );
    }
}
