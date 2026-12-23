//! The task of Windows that starts Aegis for the scheduled runs when no window is open.
//!
//! The task starts `aegis-desktop --scheduled` each hour, as the user and without
//! administrator rights. Aegis then looks if a run is due. The task itself cleans nothing.
use std::{
    io,
    path::{Path, PathBuf},
    time::Duration,
};

pub const NAME: &str = "Aegis scheduled cleanup";
/// The argument that selects a run without a window.
pub const ARG: &str = "--scheduled";
const TIMEOUT: Duration = Duration::from_secs(30);

/// Only Windows has it. On Linux, a schedule runs only while Aegis is open.
pub const SUPPORTED: bool = cfg!(windows);

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

/// The program is in quotes: its folder can have spaces.
fn create(exe: &Path) -> Vec<String> {
    let run = format!("\"{}\" {ARG}", plain(exe).display());
    let mut c = words(&["schtasks", "/Create", "/F", "/SC", "HOURLY", "/TN", NAME]);
    c.extend(["/TR".to_string(), run]);
    c
}

/// `schtasks` does not accept the `\\?\` prefix of a canonical path.
fn plain(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    PathBuf::from(s.strip_prefix(r"\\?\").unwrap_or(&s))
}

fn schtasks(cmd: &[String]) -> io::Result<crate::tool::Run> {
    let windows = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .filter(|w| w.is_absolute())
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no Windows folder"))?;
    crate::tool::run_exe(&windows.join("System32").join("schtasks.exe"), cmd, TIMEOUT)
}

/// Creates the task, or changes the program of the one that exists.
pub fn enable(exe: &Path) -> io::Result<()> {
    let r = schtasks(&create(exe))?;
    if r.success {
        return Ok(());
    }
    Err(io::Error::other(r.output))
}

/// Removes the task. A task that does not exist is not an error.
pub fn disable() -> io::Result<()> {
    if !schtasks(&words(&["schtasks", "/Query", "/TN", NAME]))?.success {
        return Ok(());
    }
    let r = schtasks(&words(&["schtasks", "/Delete", "/F", "/TN", NAME]))?;
    if r.success {
        return Ok(());
    }
    Err(io::Error::other(r.output))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_task_starts_aegis_without_more_rights() {
        let c = create(Path::new(r"\\?\C:\Program Files\Aegis\aegis-desktop.exe"));
        assert_eq!(
            c.last().unwrap(),
            r#""C:\Program Files\Aegis\aegis-desktop.exe" --scheduled"#
        );
        // `/RL HIGHEST` and `/RU` would give the task the rights of an administrator.
        assert!(!c.iter().any(|a| a == "/RL" || a == "/RU"));
    }
}
