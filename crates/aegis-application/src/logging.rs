//! Log file in the data folder of Aegis. The user can open it from Settings.
use std::{io::Write, path::PathBuf, sync::OnceLock};

/// The file rotates to `aegis.log.1` at this size. At most two files stay on disk.
const MAX_BYTES: u64 = 1 << 20;

static FILE: OnceLock<PathBuf> = OnceLock::new();

/// Sets the log folder and the panic hook. Call it once, at start.
pub fn init(dir: &std::path::Path) {
    let _ = std::fs::create_dir_all(dir);
    let _ = FILE.set(dir.join("aegis.log"));
    std::panic::set_hook(Box::new(|p| log("ERROR", &format!("panic: {p}"))));
}

pub fn path() -> Option<PathBuf> {
    FILE.get().cloned()
}

pub fn info(msg: &str) {
    log("INFO", msg);
}

pub fn error(msg: &str) {
    log("ERROR", msg);
}

fn log(level: &str, msg: &str) {
    let Some(p) = FILE.get() else { return };
    if std::fs::metadata(p).is_ok_and(|m| m.len() > MAX_BYTES) {
        let _ = std::fs::rename(p, p.with_extension("log.1"));
    }
    // A log that cannot be written must never stop the application.
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(p)
    {
        let _ = writeln!(f, "{} {level} {}", utc(now()), msg.replace('\n', " | "));
    }
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// `2026-12-17T15:04:05Z` from Unix seconds (civil-from-days, proleptic Gregorian).
fn utc(secs: u64) -> String {
    let (days, rem) = ((secs / 86_400) as i64, secs % 86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_utc_dates() {
        assert_eq!(utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(utc(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(utc(1_797_519_845), "2026-12-17T15:04:05Z");
    }
}
