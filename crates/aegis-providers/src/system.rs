//! Deep clean of Windows system folders. The list is fixed in this file: no path comes from
//! the user, from the catalog or from a scan. A clean needs administrator rights.
use aegis_cleaner::Outcome;
use serde::Serialize;
use std::{
    io,
    path::{Path, PathBuf},
};

/// A system folder that holds data which Windows creates again. Only its contents are removed.
struct Spec {
    id: &'static str,
    /// Known folder (`windows` or `program_data`) and the path below it.
    base: &'static str,
    tail: &'static [&'static str],
    en: &'static str,
    es: &'static str,
    info_en: &'static str,
    info_es: &'static str,
}

const SPECS: &[Spec] = &[
    Spec {
        id: "windows-temp",
        base: "windows",
        tail: &["Temp"],
        en: "System temporary files",
        es: "Archivos temporales del sistema",
        info_en: "Files that programs and installers left in the Windows temporary folder.",
        info_es: "Archivos que programas e instaladores dejaron en la carpeta temporal de Windows.",
    },
    Spec {
        id: "update-download",
        base: "windows",
        tail: &["SoftwareDistribution", "Download"],
        en: "Windows Update download cache",
        es: "Caché de descargas de Windows Update",
        info_en: "Update files that Windows already installed. Windows downloads them again if it needs them.",
        info_es: "Archivos de actualización que Windows ya instaló. Windows los descarga de nuevo si los necesita.",
    },
    Spec {
        id: "delivery-optimization",
        base: "windows",
        tail: &[
            "ServiceProfiles",
            "NetworkService",
            "AppData",
            "Local",
            "Microsoft",
            "Windows",
            "DeliveryOptimization",
            "Cache",
        ],
        en: "Delivery Optimization cache",
        es: "Caché de Optimización de entrega",
        info_en: "Update files that Windows keeps to share with other computers.",
        info_es: "Archivos de actualización que Windows conserva para compartir con otros equipos.",
    },
    Spec {
        id: "error-reports",
        base: "program_data",
        tail: &["Microsoft", "Windows", "WER", "ReportQueue"],
        en: "Windows error reports",
        es: "Informes de errores de Windows",
        info_en: "Reports of program crashes that wait to be sent to Microsoft.",
        info_es: "Informes de fallos de programas que esperan para enviarse a Microsoft.",
    },
    Spec {
        id: "component-logs",
        base: "windows",
        tail: &["Logs", "CBS"],
        en: "Windows component logs",
        es: "Registros de componentes de Windows",
        info_en: "Log files of the Windows servicing stack.",
        info_es: "Archivos de registro del mantenimiento de componentes de Windows.",
    },
    Spec {
        id: "crash-dumps",
        base: "windows",
        tail: &["Minidump"],
        en: "Crash dumps",
        es: "Volcados de fallos",
        info_en: "Small memory dumps that Windows wrote after a system crash.",
        info_es: "Volcados de memoria pequeños que Windows escribió tras un fallo del sistema.",
    },
];

#[derive(Debug, Clone, Serialize)]
pub struct Item {
    pub id: &'static str,
    pub path: PathBuf,
    pub en: &'static str,
    pub es: &'static str,
    pub info_en: &'static str,
    pub info_es: &'static str,
    /// The folder exists and is a real folder.
    pub present: bool,
    pub files: u64,
    /// Bytes on disk.
    pub bytes: u64,
}

fn base_dir(name: &str) -> Option<PathBuf> {
    aegis_platform::known_folders()
        .into_iter()
        .find(|(k, _)| *k == name)
        .map(|(_, p)| p)
}

fn path_of(s: &Spec, base: &Path) -> PathBuf {
    s.tail.iter().fold(base.to_path_buf(), |p, t| p.join(t))
}

/// `\\?\C:\x` and `C:\x` are the same place.
fn plain(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    PathBuf::from(s.strip_prefix(r"\\?\").unwrap_or(&s).to_string())
}

/// The folder must be a real folder, with no link in its path, and below its base folder.
fn checked(s: &Spec, base: &Path) -> io::Result<PathBuf> {
    let bad = |m: &str| io::Error::new(io::ErrorKind::InvalidInput, m.to_string());
    let p = path_of(s, base);
    let md = std::fs::symlink_metadata(&p)?;
    if aegis_platform::is_link_like(&md) || !md.is_dir() {
        return Err(bad("the system folder is not a real folder"));
    }
    let canon = plain(&std::fs::canonicalize(&p)?);
    let want = plain(&p);
    if !canon
        .to_string_lossy()
        .eq_ignore_ascii_case(&want.to_string_lossy())
        || !canon.starts_with(plain(base))
    {
        return Err(bad("a link is in the path of the system folder"));
    }
    Ok(p)
}

/// The system folders of this machine with their sizes. Windows only.
pub fn query() -> Vec<Item> {
    if !cfg!(windows) {
        return Vec::new();
    }
    SPECS
        .iter()
        .filter_map(|s| {
            let base = base_dir(s.base)?;
            let p = path_of(s, &base);
            let ok = checked(s, &base).is_ok();
            let size = if ok {
                aegis_cleaner::size_of(&p)
            } else {
                Default::default()
            };
            Some(Item {
                id: s.id,
                path: p,
                en: s.en,
                es: s.es,
                info_en: s.info_en,
                info_es: s.info_es,
                present: ok,
                files: size.files,
                bytes: size.allocated,
            })
        })
        .collect()
}

/// Deletes the contents of one system folder. This cannot be undone. Items in use stay and
/// are reported. Needs administrator rights.
pub fn clean(id: &str) -> io::Result<Outcome> {
    let s = SPECS
        .iter()
        .find(|s| s.id == id)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "unknown system folder"))?;
    if !is_elevated() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "a system folder needs administrator rights",
        ));
    }
    let base = base_dir(s.base)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "system folder not known"))?;
    aegis_cleaner::delete_contents(&checked(s, &base)?)
}

/// True when this process runs with administrator rights. Windows only.
#[cfg(windows)]
pub fn is_elevated() -> bool {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, HANDLE},
        Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY},
        System::Threading::{GetCurrentProcess, OpenProcessToken},
    };
    let mut token: HANDLE = std::ptr::null_mut();
    // SAFETY: plain Win32 calls with valid out pointers; the token is closed below.
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut e = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut len = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            &mut e as *mut _ as *mut _,
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut len,
        );
        CloseHandle(token);
        ok != 0 && e.TokenIsElevated != 0
    }
}

#[cfg(not(windows))]
pub fn is_elevated() -> bool {
    false
}

/// Starts this program again with administrator rights (the UAC prompt). The caller exits
/// after `Ok`. Windows only.
#[cfg(windows)]
pub fn relaunch_elevated() -> io::Result<()> {
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    let exe = std::env::current_exe()?;
    let wide = |s: &std::ffi::OsStr| {
        use std::os::windows::ffi::OsStrExt;
        s.encode_wide().chain(Some(0)).collect::<Vec<u16>>()
    };
    let (verb, file) = (wide("runas".as_ref()), wide(exe.as_os_str()));
    // SAFETY: the strings end with 0 and live until the call returns.
    let r = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    // ShellExecute returns a value above 32 on success.
    if (r as usize) > 32 {
        Ok(())
    } else {
        Err(io::Error::other(
            "the administrator prompt was cancelled or failed",
        ))
    }
}

#[cfg(not(windows))]
pub fn relaunch_elevated() -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "run Aegis with sudo instead",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_fixed_and_below_known_folders() {
        let mut ids = std::collections::HashSet::new();
        for s in SPECS {
            assert!(ids.insert(s.id), "duplicate id {}", s.id);
            assert!(matches!(s.base, "windows" | "program_data"));
            assert!(!s.tail.is_empty(), "never the base folder itself");
            assert!(s
                .tail
                .iter()
                .all(|t| !t.contains(['/', '\\', '.']) || *t == "Temp"));
        }
    }

    #[test]
    fn an_unknown_id_is_refused() {
        assert_eq!(
            clean("../Windows").unwrap_err().kind(),
            io::ErrorKind::NotFound
        );
    }

    #[test]
    fn a_link_as_the_folder_is_refused() {
        let base = std::env::temp_dir().join(format!("aegis-sys-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("real")).unwrap();
        let spec = Spec {
            id: "t",
            base: "windows",
            tail: &["Temp"],
            en: "",
            es: "",
            info_en: "",
            info_es: "",
        };
        // A normal folder passes.
        std::fs::create_dir_all(base.join("Temp")).unwrap();
        let base_c = std::fs::canonicalize(&base).unwrap();
        assert!(checked(&spec, &base_c).is_ok());
        // A missing folder fails.
        std::fs::remove_dir_all(base.join("Temp")).unwrap();
        assert!(checked(&spec, &base_c).is_err());
        // A directory link in place of the folder fails (Unix symlink; Windows needs rights).
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(base.join("real"), base.join("Temp")).unwrap();
            assert!(checked(&spec, &base_c).is_err());
        }
        let _ = std::fs::remove_dir_all(&base);
    }
}
