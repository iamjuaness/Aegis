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

/// State of a cleanup plan in the log.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlanStatus {
    Previewed,
    Confirmed,
    Executing,
    Completed,
    /// Some items stayed. It is never shown as a full success.
    PartiallyCompleted,
    Failed,
    Interrupted,
}

/// State of one cleanup operation in the log.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OpStatus {
    Executing,
    Completed,
    PartiallyCompleted,
    Failed,
    /// A check denied it. Nothing changed.
    Rejected,
    Interrupted,
    Restored,
}

/// Work on a quarantine that did not end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Restoring,
    Purging,
}

/// Text of a state in the database. A reader of the database knows only these values.
macro_rules! stored_as_text {
    ($($t:ident { $($v:ident = $s:literal),* })*) => {$(
        impl $t {
            pub fn as_str(self) -> &'static str {
                match self { $($t::$v => $s),* }
            }
        }
        impl std::str::FromStr for $t {
            type Err = AegisError;
            fn from_str(s: &str) -> Result<Self, AegisError> {
                match s {
                    $($s => Ok($t::$v),)*
                    _ => Err(AegisError::Denied(format!("unknown state: {s}"))),
                }
            }
        }
    )*};
}
stored_as_text! {
    PlanStatus {
        Previewed = "Previewed", Confirmed = "Confirmed", Executing = "Executing",
        Completed = "Completed", PartiallyCompleted = "PartiallyCompleted", Failed = "Failed",
        Interrupted = "Interrupted"
    }
    OpStatus {
        Executing = "Executing", Completed = "Completed",
        PartiallyCompleted = "PartiallyCompleted", Failed = "Failed", Rejected = "Rejected",
        Interrupted = "Interrupted", Restored = "Restored"
    }
    Phase { Restoring = "restoring", Purging = "purging" }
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
