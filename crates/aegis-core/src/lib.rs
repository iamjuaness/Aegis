//! Tipos compartidos. No depende de infraestructura ni de UI.
use serde::{Deserialize, Serialize};

/// Clasificacion de seguridad de un candidato (spec 2.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SafetyClass {
    Safe,
    Conditional,
    Review,
    Protected,
    Forbidden,
}

/// Identidad estable de un archivo (volumen + id), para detectar cambios entre analisis y limpieza.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileIdentity {
    pub volume: u64,
    pub file_id: u64,
}

#[derive(Debug, thiserror::Error)]
pub enum AegisError {
    #[error("operacion denegada: {0}")]
    Denied(String),
    #[error("io: {0}")]
    Io(String),
}
