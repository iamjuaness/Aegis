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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FileIdentity {
    pub volume: u64,
    pub file_id: u64,
}

#[derive(Debug, thiserror::Error)]
pub enum AegisError {
    #[error("operation denied: {0}")]
    Denied(String),
    #[error("io: {0}")]
    Io(String),
}

/// Version del esquema de modelos compartidos; subir al cambiar contratos persistidos o por IPC.
pub const MODEL_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ScanId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RuleId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum JobStatus {
    Pending,
    Running,
    Completed,
    Failed,
    Cancelled,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_roundtrip_json() {
        let s = serde_json::to_string(&ScanId(7)).unwrap();
        assert_eq!(serde_json::from_str::<ScanId>(&s).unwrap(), ScanId(7));
    }
}
