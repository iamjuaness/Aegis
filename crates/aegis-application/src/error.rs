//! Errors of the use cases. The UI gets a code and a detail, and shows the text of the code in
//! the language of the user. The detail is technical text, for example from the system.
use serde::Serialize;

#[derive(Debug, thiserror::Error, Serialize)]
#[serde(tag = "code", content = "detail", rename_all = "snake_case")]
pub enum AppError {
    #[error("no scan results")]
    NoScan,
    #[error("unknown item: {0}")]
    Unknown(&'static str),
    #[error("a scan is running")]
    ScanRunning,
    #[error("a cleanup is running")]
    CleanupRunning,
    #[error("a cleanup that cannot be undone needs an explicit confirmation")]
    NeedsConfirmation,
    /// The quarantine does not hold what Aegis put in it. The UI asks the user, and calls
    /// again with `accept_changes`.
    #[error("the files in quarantine changed")]
    QuarantineChanged,
    #[error("this quarantine is not on disk any more")]
    QuarantineGone,
    /// The folder or the manifest does not agree with the log.
    #[error("the quarantine is not valid: {0}")]
    QuarantineInvalid(&'static str),
    #[error("the deletion of this quarantine already started")]
    PurgeStarted,
    #[error("the original location is not safe")]
    UnsafeOrigin,
    #[error("rule {0} cannot be scheduled")]
    NotSchedulable(String),
    #[error("denied: {0}")]
    Denied(String),
    /// A tool of another program failed.
    #[error("{0}")]
    Tool(String),
    #[error("{0}")]
    Io(String),
    #[error("{0}")]
    Storage(String),
    #[error("{0}")]
    Update(String),
    #[error("{0}")]
    Internal(String),
}

pub type Result<T> = std::result::Result<T, AppError>;

impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        AppError::Io(e.to_string())
    }
}
impl From<aegis_storage::StorageError> for AppError {
    fn from(e: aegis_storage::StorageError) -> Self {
        AppError::Storage(e.to_string())
    }
}
impl From<aegis_core::AegisError> for AppError {
    fn from(e: aegis_core::AegisError) -> Self {
        match e {
            aegis_core::AegisError::Denied(d) => AppError::Denied(d),
            aegis_core::AegisError::Io(d) => AppError::Io(d),
        }
    }
}
impl<T> From<std::sync::PoisonError<T>> for AppError {
    fn from(e: std::sync::PoisonError<T>) -> Self {
        AppError::Internal(e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ui_gets_a_code() {
        let j = |e: AppError| serde_json::to_string(&e).unwrap();
        assert_eq!(j(AppError::NoScan), r#"{"code":"no_scan"}"#);
        assert_eq!(j(AppError::Io("x".into())), r#"{"code":"io","detail":"x"}"#);
    }
}
