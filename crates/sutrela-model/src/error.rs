//! Error común del contrato.

/// Resultado con el error común de Sutrela.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Error común. Cada crate puede tener los suyos y convertirlos a este en las fronteras.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("entrada no válida: {0}")]
    Invalid(String),
    #[error("no encontrado: {0}")]
    NotFound(String),
    #[error("formato no soportado: {0}")]
    Unsupported(String),
    #[error("E/S: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON: {0}")]
    Json(#[from] serde_json::Error),
}
