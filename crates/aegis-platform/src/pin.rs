//! Safe file operations against a path that another program can change at the same time.
//!
//! A path is only a name: between a check and its use, another program can put a link or
//! another folder there. A `Pin` holds the folder itself open. On Windows the handle does not
//! share the delete right, so nobody can move, replace or delete the folder (or a folder above
//! it) while the pin lives. On Linux nobody can be stopped, so each access goes through the
//! open descriptor and not through the name.
use crate::is_link_like;
use aegis_core::FileIdentity;
use std::{
    ffi::{OsStr, OsString},
    fs::File,
    io,
    path::{Path, PathBuf},
};

/// A real folder that stays open.
#[derive(Debug)]
pub struct Pin {
    file: File,
    path: PathBuf,
    id: FileIdentity,
}

impl Pin {
    /// Opens the folder at `path`. A link at the last part of the path is refused.
    pub fn open(path: &Path) -> io::Result<Pin> {
        Self::open_as(path, path)
    }

    /// Opens a folder in this one. Nobody can redirect the path between the two.
    pub fn child(&self, name: &OsStr) -> io::Result<Pin> {
        Self::open_as(&self.at(name), &self.path.join(name))
    }

    fn open_as(access: &Path, shown: &Path) -> io::Result<Pin> {
        let file = open_dir(access)?;
        let md = file.metadata()?;
        if is_link_like(&md) || !md.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "not a real folder",
            ));
        }
        let id = identity_of(&file)?;
        Ok(Pin {
            file,
            path: shown.to_path_buf(),
            id,
        })
    }

    /// The path for messages and for the log.
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn identity(&self) -> FileIdentity {
        self.id
    }

    /// The path to use for an item in this folder.
    pub fn at(&self, name: &OsStr) -> PathBuf {
        self.base().join(name)
    }

    #[cfg(target_os = "linux")]
    fn base(&self) -> PathBuf {
        use std::os::fd::AsRawFd;
        PathBuf::from(format!("/proc/self/fd/{}", self.file.as_raw_fd()))
    }

    #[cfg(not(target_os = "linux"))]
    fn base(&self) -> PathBuf {
        self.path.clone()
    }

    /// Names of the items in this folder, sorted.
    pub fn names(&self) -> io::Result<Vec<OsString>> {
        let mut v: Vec<OsString> = std::fs::read_dir(self.base())?
            .map(|e| e.map(|e| e.file_name()))
            .collect::<io::Result<_>>()?;
        v.sort();
        Ok(v)
    }

    /// Writes the names of this folder to the disk (Unix). Windows does this by itself.
    pub fn sync(&self) -> io::Result<()> {
        #[cfg(unix)]
        self.file.sync_all()?;
        #[cfg(windows)]
        let _ = &self.file;
        Ok(())
    }
}

#[cfg(windows)]
fn open_dir(path: &Path) -> io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ, FILE_SHARE_WRITE,
    };
    std::fs::OpenOptions::new()
        .read(true)
        // No FILE_SHARE_DELETE: this is what holds the folder in its place.
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
}

#[cfg(unix)]
fn open_dir(path: &Path) -> io::Result<File> {
    use std::os::unix::fs::OpenOptionsExt;
    std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
        .open(path)
}

#[cfg(windows)]
pub(crate) fn identity_of(f: &File) -> io::Result<FileIdentity> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
    };
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    // SAFETY: the handle is valid while `f` lives, and `info` is a buffer of the right size.
    if unsafe { GetFileInformationByHandle(f.as_raw_handle() as _, &mut info) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(FileIdentity {
        volume: info.dwVolumeSerialNumber as u64,
        file_id: ((info.nFileIndexHigh as u64) << 32) | info.nFileIndexLow as u64,
    })
}

#[cfg(unix)]
pub(crate) fn identity_of(f: &File) -> io::Result<FileIdentity> {
    use std::os::unix::fs::MetadataExt;
    let m = f.metadata()?;
    Ok(FileIdentity {
        volume: m.dev(),
        file_id: m.ino(),
    })
}

/// Moves `from` to `to` and never replaces an item. `std::fs::rename` replaces a file that
/// appears at `to` after the check.
#[cfg(windows)]
pub fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::MoveFileExW;
    // The `\\?\` prefix removes the limit of 260 characters.
    let wide = |p: &Path| {
        let p: PathBuf = p.components().collect();
        let mut s = OsString::new();
        if p.is_absolute() && !p.as_os_str().to_string_lossy().starts_with(r"\\") {
            s.push(r"\\?\");
        }
        s.push(p);
        s.encode_wide().chain([0]).collect::<Vec<u16>>()
    };
    let (from, to) = (wide(from), wide(to));
    // SAFETY: both strings end with 0 and live until the call returns.
    if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 0) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(target_os = "linux")]
pub fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    use std::{ffi::CString, os::unix::ffi::OsStrExt};
    let c = |p: &Path| CString::new(p.as_os_str().as_bytes()).map_err(io::Error::other);
    let (f, t) = (c(from)?, c(to)?);
    // SAFETY: both strings end with 0 and live until the call returns.
    let r = unsafe {
        libc::renameat2(
            libc::AT_FDCWD,
            f.as_ptr(),
            libc::AT_FDCWD,
            t.as_ptr(),
            libc::RENAME_NOREPLACE,
        )
    };
    if r == 0 {
        return Ok(());
    }
    let e = io::Error::last_os_error();
    // Some file systems do not know the flag. The check then comes just before the move.
    if matches!(e.raw_os_error(), Some(libc::EINVAL | libc::ENOSYS)) {
        return rename_checked(from, to);
    }
    Err(e)
}

#[cfg(all(unix, not(target_os = "linux")))]
pub fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    rename_checked(from, to)
}

#[cfg(unix)]
fn rename_checked(from: &Path, to: &Path) -> io::Result<()> {
    if std::fs::symlink_metadata(to).is_ok() {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    std::fs::rename(from, to)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("aegis-pin-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        fs::canonicalize(d).unwrap()
    }

    #[test]
    fn a_pinned_folder_cannot_be_redirected() {
        let t = tmp("swap");
        fs::create_dir_all(t.join("a/b")).unwrap();
        fs::write(t.join("a/b/mine"), "1").unwrap();
        fs::create_dir_all(t.join("other/b")).unwrap();
        let a = Pin::open(&t.join("a")).unwrap();
        let b = a.child("b".as_ref()).unwrap();
        // Another program tries to put a different folder in place of `a`.
        let moved = fs::rename(t.join("a"), t.join("old")).is_ok();
        assert_eq!(moved, !cfg!(windows), "Windows refuses the move");
        if moved {
            fs::rename(t.join("other"), t.join("a")).unwrap();
        }
        // The pins still reach the first folder.
        assert_eq!(b.names().unwrap(), ["mine"]);
        assert_eq!(a.child("b".as_ref()).unwrap().identity(), b.identity());
        // A write in a pinned folder is possible.
        fs::remove_file(b.at("mine".as_ref())).unwrap();
        assert!(b.names().unwrap().is_empty());
        drop((a, b));
        fs::remove_dir_all(t).unwrap();
    }

    #[test]
    fn a_link_or_a_file_is_refused() {
        let t = tmp("link");
        fs::create_dir(t.join("real")).unwrap();
        fs::write(t.join("file"), "1").unwrap();
        assert!(Pin::open(&t.join("file")).is_err());
        assert!(Pin::open(&t.join("none")).is_err());
        #[cfg(unix)]
        std::os::unix::fs::symlink(t.join("real"), t.join("link")).unwrap();
        #[cfg(windows)]
        assert!(std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .args([t.join("link"), t.join("real")])
            .output()
            .unwrap()
            .status
            .success());
        assert!(Pin::open(&t.join("link")).is_err());
        assert!(Pin::open(&t.join("real")).is_ok());
        fs::remove_dir_all(t).unwrap();
    }

    #[test]
    fn rename_new_never_replaces() {
        let t = tmp("ren");
        let (a, b, c) = (t.join("a"), t.join("b"), t.join("c"));
        fs::write(&a, "a").unwrap();
        fs::write(&b, "b").unwrap();
        assert!(rename_new(&a, &b).is_err());
        assert_eq!(fs::read(&b).unwrap(), b"b");
        rename_new(&a, &c).unwrap();
        assert_eq!(fs::read(&c).unwrap(), b"a");
        fs::remove_dir_all(t).unwrap();
    }
}
