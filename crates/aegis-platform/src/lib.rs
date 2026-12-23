//! Integraciones nativas Windows/Linux detras de un trait, para poder simularlas en tests.
use aegis_core::{AegisError, FileIdentity};
use serde::Serialize;
use std::path::{Path, PathBuf};

mod pin;
pub use pin::{rename_new, Pin};

#[derive(Debug, Clone, Serialize)]
pub struct VolumeInfo {
    pub name: String,
    pub mount_point: PathBuf,
    pub fs_type: String,
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub removable: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct OsInfo {
    pub os: String,
    pub version: String,
    pub arch: String,
}

pub trait Platform {
    /// Volumenes montados (incluye tipo de sistema de archivos y mount point).
    fn volumes(&self) -> Vec<VolumeInfo>;
    fn file_identity(&self, path: &Path) -> Result<FileIdentity, AegisError>;
    fn is_read_only(&self, path: &Path) -> Result<bool, AegisError>;
    fn os_info(&self) -> OsInfo;
    fn user_data_dir(&self) -> Result<PathBuf, AegisError>;
}

pub struct NativePlatform;

fn io(e: std::io::Error) -> AegisError {
    AegisError::Io(e.to_string())
}

impl Platform for NativePlatform {
    fn volumes(&self) -> Vec<VolumeInfo> {
        sysinfo::Disks::new_with_refreshed_list()
            .iter()
            .map(|d| VolumeInfo {
                name: d.name().to_string_lossy().into_owned(),
                mount_point: d.mount_point().to_path_buf(),
                fs_type: d.file_system().to_string_lossy().into_owned(),
                total_bytes: d.total_space(),
                available_bytes: d.available_space(),
                removable: d.is_removable(),
            })
            .collect()
    }

    #[cfg(unix)]
    fn file_identity(&self, path: &Path) -> Result<FileIdentity, AegisError> {
        use std::os::unix::fs::MetadataExt;
        // No sigue symlinks: la identidad es la del enlace mismo.
        let m = std::fs::symlink_metadata(path).map_err(io)?;
        Ok(FileIdentity {
            volume: m.dev(),
            file_id: m.ino(),
        })
    }

    #[cfg(windows)]
    fn file_identity(&self, path: &Path) -> Result<FileIdentity, AegisError> {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::{
            FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
        };
        // BACKUP_SEMANTICS permite abrir directorios; OPEN_REPARSE_POINT no sigue enlaces.
        let f = std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(path)
            .map_err(io)?;
        pin::identity_of(&f).map_err(io)
    }

    // shortcut: solo el atributo read-only, sin ACL/permisos por usuario; ampliar en Etapa 1 si el scanner lo necesita.
    fn is_read_only(&self, path: &Path) -> Result<bool, AegisError> {
        Ok(std::fs::metadata(path)
            .map_err(io)?
            .permissions()
            .readonly())
    }

    fn os_info(&self) -> OsInfo {
        OsInfo {
            os: sysinfo::System::name().unwrap_or_else(|| std::env::consts::OS.into()),
            version: sysinfo::System::long_os_version().unwrap_or_default(),
            arch: std::env::consts::ARCH.into(),
        }
    }

    fn user_data_dir(&self) -> Result<PathBuf, AegisError> {
        dirs::data_dir()
            .map(|d| d.join("Aegis"))
            .ok_or_else(|| AegisError::Io("no user data directory".into()))
    }
}

/// Known folders of this user and system, by the names that the rule catalog uses.
/// Paths are canonical, like the scanner roots. A folder that is not known is left out.
pub fn known_folders() -> Vec<(&'static str, PathBuf)> {
    let env = |k: &str| std::env::var_os(k).map(PathBuf::from);
    let mut v = vec![
        ("home", dirs::home_dir()),
        ("cache", dirs::cache_dir()),
        ("config", dirs::config_dir()),
        ("data", dirs::data_dir()),
        ("temp", Some(std::env::temp_dir())),
    ];
    if cfg!(windows) {
        v.extend([
            ("local_app_data", dirs::data_local_dir()),
            ("app_data", dirs::data_dir()),
            ("windows", env("SystemRoot")),
            ("program_files", env("ProgramFiles")),
            ("program_files_x86", env("ProgramFiles(x86)")),
            ("program_data", env("ProgramData")),
            // "C:" alone means the current folder of drive C. Add the separator.
            (
                "system_drive",
                env("SystemDrive").map(|d| {
                    let mut s = d.into_os_string();
                    s.push("\\");
                    PathBuf::from(s)
                }),
            ),
        ]);
    }
    v.into_iter()
        .filter_map(|(k, p)| {
            let p = p?;
            Some((k, std::fs::canonicalize(&p).unwrap_or(p)))
        })
        .collect()
}

/// Lowercase names of the running processes.
pub fn running_processes() -> std::collections::HashSet<String> {
    let mut s = sysinfo::System::new();
    s.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    s.processes()
        .values()
        .map(|p| p.name().to_string_lossy().to_lowercase())
        .collect()
}

/// Atributo de reparse point (symlinks, junctions, placeholders de nube): el scanner no los sigue.
#[cfg(windows)]
pub fn is_link_like(md: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    md.file_type().is_symlink() || md.file_attributes() & 0x400 != 0
}

#[cfg(unix)]
pub fn is_link_like(md: &std::fs::Metadata) -> bool {
    md.file_type().is_symlink()
}

/// The identity of a file on its volume, and how many names (hard links) it has. It does not
/// read the contents.
#[cfg(unix)]
pub fn link_count(path: &Path) -> std::io::Result<(u64, u32)> {
    use std::os::unix::fs::MetadataExt;
    let m = std::fs::symlink_metadata(path)?;
    Ok((m.ino(), m.nlink() as u32))
}

#[cfg(windows)]
pub fn link_count(path: &Path) -> std::io::Result<(u64, u32)> {
    use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
    use windows_sys::Win32::Storage::FileSystem::{
        GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION, FILE_FLAG_OPEN_REPARSE_POINT,
        FILE_READ_ATTRIBUTES,
    };
    let f = std::fs::OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    // SAFETY: the struct holds only numbers, so zeros are a valid value.
    let mut i: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    // SAFETY: the handle belongs to `f` and `i` is valid for writes.
    if unsafe { GetFileInformationByHandle(f.as_raw_handle(), &mut i) } == 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok((
        (i.nFileIndexHigh as u64) << 32 | i.nFileIndexLow as u64,
        i.nNumberOfLinks,
    ))
}

/// Bytes realmente ocupados en disco por un archivo (distinto del tamano logico).
#[cfg(unix)]
pub fn allocated_size(_path: &Path, md: &std::fs::Metadata) -> u64 {
    use std::os::unix::fs::MetadataExt;
    md.blocks() * 512
}

// shortcut: Windows usa el tamano comprimido/sparse y redondea a clusters de 4096; no consulta el
// tamano real de cluster del volumen. Mejorar con GetDiskFreeSpaceW si el analisis lo exige.
#[cfg(windows)]
pub fn allocated_size(path: &Path, md: &std::fs::Metadata) -> u64 {
    use std::os::windows::{ffi::OsStrExt, fs::MetadataExt};
    use windows_sys::Win32::Storage::FileSystem::GetCompressedFileSizeW;
    const CLUSTER: u64 = 4096;
    const COMPRESSED_OR_SPARSE: u32 = 0x800 | 0x200;
    // Only compressed and sparse files have a different size on disk.
    // This check prevents one system call for each file.
    if md.file_attributes() & COMPRESSED_OR_SPARSE == 0 {
        return md.len().div_ceil(CLUSTER) * CLUSTER;
    }
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut high = 0u32;
    // SAFETY: `wide` termina en NUL y `high` es un u32 valido para escritura.
    let low = unsafe { GetCompressedFileSizeW(wide.as_ptr(), &mut high) };
    let size = if low == u32::MAX && std::io::Error::last_os_error().raw_os_error() != Some(0) {
        md.len()
    } else {
        ((high as u64) << 32) | low as u64
    };
    size.div_ceil(CLUSTER) * CLUSTER
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("aegis-plat-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn identity_is_stable_and_distinct() {
        let d = tmp("id");
        let (a, b) = (d.join("a"), d.join("b"));
        std::fs::write(&a, "x").unwrap();
        std::fs::write(&b, "x").unwrap();
        let p = NativePlatform;
        assert_eq!(p.file_identity(&a).unwrap(), p.file_identity(&a).unwrap());
        assert_ne!(p.file_identity(&a).unwrap(), p.file_identity(&b).unwrap());
        assert!(p.file_identity(&d).is_ok());
        assert!(p.file_identity(&d.join("nope")).is_err());
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn identity_changes_when_file_replaced() {
        let d = tmp("swap");
        let a = d.join("a");
        let tmpf = d.join("t");
        std::fs::write(&a, "1").unwrap();
        let p = NativePlatform;
        let before = p.file_identity(&a).unwrap();
        std::fs::write(&tmpf, "2").unwrap();
        std::fs::remove_file(&a).unwrap();
        std::fs::rename(&tmpf, &a).unwrap();
        // Un reemplazo debe ser detectable (spec: IdentityChanged); un inodo reciclado seria falso negativo.
        assert_ne!(before, p.file_identity(&a).unwrap());
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn finds_folders_and_processes() {
        let f = known_folders();
        let home = &f.iter().find(|(k, _)| *k == "home").unwrap().1;
        assert!(home.is_absolute());
        // Linux cuts process names to 15 characters, so do not look for this test by name.
        let procs = running_processes();
        assert!(!procs.is_empty() && procs.iter().all(|p| *p == p.to_lowercase()));
    }

    #[test]
    fn reports_environment() {
        let p = NativePlatform;
        assert!(!p.volumes().is_empty());
        assert!(p.user_data_dir().unwrap().ends_with("Aegis"));
        assert!(!p.os_info().arch.is_empty());
        let d = tmp("ro");
        assert!(!p.is_read_only(&d).unwrap());
        std::fs::remove_dir_all(d).ok();
    }
}
