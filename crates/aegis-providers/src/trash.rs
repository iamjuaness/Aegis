//! Trash manager: the size of the Recycle Bin (Windows) or of the trash of the user (Linux),
//! and how to empty it with the mechanism of the OS.
use aegis_cleaner::Outcome;
use serde::Serialize;
use std::{io, path::Path};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct TrashInfo {
    pub files: u64,
    /// Bytes on disk.
    pub bytes: u64,
}

/// Sub-folders of a freedesktop.org trash. `files` holds the items, `info` their origin.
const TRASH_PARTS: &[&str] = &["files", "info", "expunged"];

/// Size of a freedesktop.org trash folder.
pub fn query_dir(trash: &Path) -> TrashInfo {
    let s = aegis_cleaner::size_of(&trash.join("files"));
    TrashInfo {
        files: s.files,
        bytes: s.allocated,
    }
}

/// Empties a freedesktop.org trash folder. The trash folder must be a real folder: a link
/// is refused, and links inside are removed as links, never followed.
pub fn empty_dir(trash: &Path) -> io::Result<Outcome> {
    let md = std::fs::symlink_metadata(trash)?;
    if aegis_platform::is_link_like(&md) || !md.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "the trash is not a real folder",
        ));
    }
    let mut total = Outcome::default();
    for part in TRASH_PARTS {
        let dir = trash.join(part);
        let Ok(md) = std::fs::symlink_metadata(&dir) else {
            continue;
        };
        if aegis_platform::is_link_like(&md) || !md.is_dir() {
            continue;
        }
        let o = aegis_cleaner::delete_contents(&dir, None)?;
        // Only `files` holds the items of the user; `info` holds small records.
        if *part == "files" {
            total.files += o.files;
            total.bytes += o.bytes;
        }
        total.failed += o.failed;
        total.errors.extend(o.errors);
    }
    Ok(total)
}

/// Trash folder of the user on Linux: `$XDG_DATA_HOME/Trash`.
// shortcut: only the trash in the home; the `.Trash-<uid>` folders of other volumes are not
// read. Add them when a user asks for removable drives.
#[cfg(unix)]
pub fn home_trash() -> Option<std::path::PathBuf> {
    dirs::data_dir().map(|d| d.join("Trash"))
}

#[cfg(unix)]
pub fn query() -> io::Result<TrashInfo> {
    Ok(home_trash().map(|t| query_dir(&t)).unwrap_or_default())
}

#[cfg(unix)]
pub fn empty() -> io::Result<Outcome> {
    match home_trash() {
        Some(t) if t.exists() => empty_dir(&t),
        _ => Ok(Outcome::default()),
    }
}

/// Size of the Recycle Bin of all drives.
#[cfg(windows)]
pub fn query() -> io::Result<TrashInfo> {
    use windows_sys::Win32::UI::Shell::{SHQueryRecycleBinW, SHQUERYRBINFO};
    let mut info = SHQUERYRBINFO {
        cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32,
        i64Size: 0,
        i64NumItems: 0,
    };
    // SAFETY: a null root means all drives; `info` is a buffer of the size that cbSize gives.
    let hr = unsafe { SHQueryRecycleBinW(std::ptr::null(), &mut info) };
    if hr < 0 {
        return Err(io::Error::from_raw_os_error(hr));
    }
    Ok(TrashInfo {
        files: info.i64NumItems.max(0) as u64,
        bytes: info.i64Size.max(0) as u64,
    })
}

/// Empties the Recycle Bin of all drives with the Windows Shell. There is no confirmation
/// dialog: the app asks the user before it calls this function.
#[cfg(windows)]
pub fn empty() -> io::Result<Outcome> {
    use windows_sys::Win32::UI::Shell::{
        SHEmptyRecycleBinW, SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND,
    };
    let before = query()?;
    if before.files == 0 {
        return Ok(Outcome::default());
    }
    // SAFETY: no owner window and a null root (all drives); the flags are constants.
    let hr = unsafe {
        SHEmptyRecycleBinW(
            std::ptr::null_mut(),
            std::ptr::null(),
            SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND,
        )
    };
    let after = query().unwrap_or_default();
    if hr < 0 && after.files == before.files {
        return Err(io::Error::from_raw_os_error(hr));
    }
    Ok(Outcome {
        files: before.files.saturating_sub(after.files),
        bytes: before.bytes.saturating_sub(after.bytes),
        failed: after.files,
        errors: Vec::new(),
    })
}
