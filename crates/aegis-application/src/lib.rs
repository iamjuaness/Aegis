//! Use cases that combine the engine crates.
pub mod apps;
pub mod cleanup;
pub mod deep;
pub mod error;
pub mod insights;
pub mod intelligence;
pub mod leftover;
pub mod logging;
pub mod providers;
pub mod scan;
pub mod schedule;

/// Seconds since the Unix epoch.
pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}
