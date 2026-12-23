//! Deep clean of Windows system folders. The list is fixed in this file: no path comes from
//! the user, from the catalog or from a scan. A clean needs administrator rights.
use aegis_cleaner::Outcome;
use serde::Serialize;
use std::{
    io,
    path::{Path, PathBuf},
};

/// Id of the component store (WinSxS). Only DISM, the tool of Windows, cleans it.
const COMPONENT_STORE: &str = "component-store";
/// No `/ResetBase`: that option stops the removal of the updates that are installed now.
const DISM: &[&str] = &[
    "dism",
    "/Online",
    "/English",
    "/Cleanup-Image",
    "/StartComponentCleanup",
];
/// DISM can be slow, and a stop in the middle is bad.
const DISM_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(4 * 3600);

/// A system folder that holds data which Windows creates again. Only its contents are removed.
/// `memory-dump` is a file: the file itself is removed.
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
    Spec {
        id: "system-temp",
        base: "windows",
        tail: &["SystemTemp"],
        en: "Temporary files of Windows services",
        es: "Archivos temporales de los servicios de Windows",
        info_en: "Files that Windows services left in their own temporary folder.",
        info_es: "Archivos que los servicios de Windows dejaron en su propia carpeta temporal.",
    },
    Spec {
        id: "error-report-archive",
        base: "program_data",
        tail: &["Microsoft", "Windows", "WER", "ReportArchive"],
        en: "Old Windows error reports",
        es: "Informes de errores antiguos de Windows",
        info_en: "Reports of program crashes that Windows already processed.",
        info_es: "Informes de fallos de programas que Windows ya procesó.",
    },
    Spec {
        id: "error-report-temp",
        base: "program_data",
        tail: &["Microsoft", "Windows", "WER", "Temp"],
        en: "Temporary files of error reports",
        es: "Archivos temporales de informes de errores",
        info_en: "Data that Windows collected to write the reports of program crashes.",
        info_es: "Datos que Windows reunió para escribir los informes de fallos de programas.",
    },
    Spec {
        id: "dism-logs",
        base: "windows",
        tail: &["Logs", "DISM"],
        en: "Windows image tool logs",
        es: "Registros de la herramienta de imagen de Windows",
        info_en: "Log files of DISM, the tool that repairs Windows.",
        info_es: "Archivos de registro de DISM, la herramienta que repara Windows.",
    },
    Spec {
        id: "update-logs",
        base: "program_data",
        tail: &["USOShared", "Logs"],
        en: "Windows Update logs",
        es: "Registros de Windows Update",
        info_en: "Log files of the update service.",
        info_es: "Archivos de registro del servicio de actualización.",
    },
    Spec {
        id: "kernel-reports",
        base: "windows",
        tail: &["LiveKernelReports"],
        en: "Hardware error dumps",
        es: "Volcados de errores de hardware",
        info_en: "Memory dumps that Windows wrote when a driver or a device stopped. They can be large.",
        info_es: "Volcados de memoria que Windows escribió cuando un controlador o un dispositivo dejó de responder. Pueden ser grandes.",
    },
    Spec {
        id: "memory-dump",
        base: "windows",
        tail: &["MEMORY.DMP"],
        en: "Full memory dump",
        es: "Volcado de memoria completo",
        info_en: "The memory of the computer at the last system crash. Only a technician needs it.",
        info_es: "La memoria del equipo en el último fallo del sistema. Solo la necesita un técnico.",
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
    /// A tool of Windows cleans it, and the size is known only after the clean.
    pub tool: bool,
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

/// The folder (or the dump file) must be real, with no link in its path, and below its base
/// folder.
fn checked(s: &Spec, base: &Path) -> io::Result<PathBuf> {
    let bad = |m: &str| io::Error::new(io::ErrorKind::InvalidInput, m.to_string());
    let p = path_of(s, base);
    let md = std::fs::symlink_metadata(&p)?;
    let file = s.id == "memory-dump";
    if aegis_platform::is_link_like(&md) || md.is_dir() == file {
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
    let store = base_dir("windows").map(|w| Item {
        id: COMPONENT_STORE,
        path: w.join("WinSxS"),
        en: "Replaced Windows components",
        es: "Componentes de Windows reemplazados",
        info_en: "Windows removes the old versions of its components with its own tool (DISM). After this, you cannot uninstall the updates that a newer one replaced. It can take many minutes.",
        info_es: "Windows quita las versiones antiguas de sus componentes con su propia herramienta (DISM). Después no puedes desinstalar las actualizaciones que otra más nueva reemplazó. Puede tardar muchos minutos.",
        tool: true,
        present: dism(&w).is_file(),
        files: 0,
        bytes: 0,
    });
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
                tool: false,
                present: ok,
                files: size.files,
                bytes: size.allocated,
            })
        })
        .chain(store)
        .collect()
}

fn dism(windows: &Path) -> PathBuf {
    windows.join("System32").join("Dism.exe")
}

/// Free bytes on the drive of `p`.
fn free_on(p: &Path) -> u64 {
    use aegis_platform::Platform;
    aegis_platform::NativePlatform
        .volumes()
        .into_iter()
        .find(|v| plain(p).starts_with(plain(&v.mount_point)))
        .map_or(0, |v| v.available_bytes)
}

fn clean_component_store() -> io::Result<Outcome> {
    let windows = base_dir("windows")
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "system folder not known"))?;
    let cmd: Vec<String> = DISM.iter().map(|s| s.to_string()).collect();
    let before = free_on(&windows);
    let run = crate::tool::run_exe(&dism(&plain(&windows)), &cmd, DISM_TIMEOUT)?;
    // 3010: DISM did the work, and Windows completes it at the next restart.
    if !run.success && run.code != Some(3010) {
        return Err(io::Error::other(format!("{}: {}", run.command, run.output)));
    }
    Ok(Outcome {
        bytes: free_on(&windows).saturating_sub(before),
        ..Outcome::default()
    })
}

/// Deletes the contents of one system folder. This cannot be undone. Items in use stay and
/// are reported. Needs administrator rights.
pub fn clean(id: &str) -> io::Result<Outcome> {
    let spec = SPECS.iter().find(|s| s.id == id);
    if spec.is_none() && id != COMPONENT_STORE {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "unknown system folder",
        ));
    }
    if !is_elevated() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "a system folder needs administrator rights",
        ));
    }
    let Some(s) = spec else {
        return clean_component_store();
    };
    let base = base_dir(s.base)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "system folder not known"))?;
    let p = checked(s, &base)?;
    if p.is_file() {
        return aegis_cleaner::delete_item(&p, None);
    }
    aegis_cleaner::delete_contents(&p, None)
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

#[cfg(windows)]
fn wide(s: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    s.as_ref().encode_wide().chain(Some(0)).collect()
}

/// Starts a program as the Explorer does: Windows asks for administrator rights when the
/// program needs them. The verb `runas` always asks.
#[cfg(windows)]
pub(crate) fn shell_start(verb: &str, exe: &Path, args: &str) -> io::Result<()> {
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    let dir = wide(exe.parent().unwrap_or(exe));
    let (verb, file, args) = (wide(verb), wide(exe), wide(args));
    // SAFETY: the strings end with 0 and live until the call returns.
    let r = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            args.as_ptr(),
            dir.as_ptr(),
            SW_SHOWNORMAL,
        )
    };
    // ShellExecute returns a value above 32 on success.
    if (r as usize) > 32 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

/// Starts a program with the rights of the desktop, not with the ones of Aegis. The token of
/// the Explorer has them.
#[cfg(windows)]
pub(crate) fn start_as_user(exe: &Path, args: &str) -> io::Result<()> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::{
        Foundation::{CloseHandle, HANDLE},
        Security::{
            DuplicateTokenEx, SecurityImpersonation, TokenPrimary, TOKEN_ADJUST_DEFAULT,
            TOKEN_ADJUST_SESSIONID, TOKEN_ASSIGN_PRIMARY, TOKEN_DUPLICATE, TOKEN_QUERY,
        },
        System::Threading::{
            CreateProcessWithTokenW, OpenProcess, OpenProcessToken, LOGON_WITH_PROFILE,
            PROCESS_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION, STARTUPINFOW,
        },
        UI::WindowsAndMessaging::{GetShellWindow, GetWindowThreadProcessId},
    };
    struct Owned(HANDLE);
    impl Drop for Owned {
        fn drop(&mut self) {
            // SAFETY: this value owns the handle.
            unsafe { CloseHandle(self.0) };
        }
    }
    let check = |ok: i32| {
        if ok == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    };
    let file = wide(exe);
    let dir = wide(exe.parent().unwrap_or(exe));
    let mut line = wide(format!("\"{}\" {args}", exe.display()));
    // SAFETY: the strings end with 0 and live until the calls return, the structures have the
    // size that they declare, and each handle that Windows gives goes into one `Owned`.
    unsafe {
        let window = GetShellWindow();
        if window.is_null() {
            return Err(io::Error::other("the Explorer is not open"));
        }
        let mut pid = 0;
        GetWindowThreadProcessId(window, &mut pid);
        let shell = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        check(i32::from(!shell.is_null()))?;
        let shell = Owned(shell);
        let mut token: HANDLE = null_mut();
        check(OpenProcessToken(shell.0, TOKEN_DUPLICATE, &mut token))?;
        let token = Owned(token);
        let rights = TOKEN_QUERY
            | TOKEN_ASSIGN_PRIMARY
            | TOKEN_DUPLICATE
            | TOKEN_ADJUST_DEFAULT
            | TOKEN_ADJUST_SESSIONID;
        let mut own: HANDLE = null_mut();
        check(DuplicateTokenEx(
            token.0,
            rights,
            null(),
            SecurityImpersonation,
            TokenPrimary,
            &mut own,
        ))?;
        let own = Owned(own);
        let mut start: STARTUPINFOW = std::mem::zeroed();
        start.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
        let mut info: PROCESS_INFORMATION = std::mem::zeroed();
        check(CreateProcessWithTokenW(
            own.0,
            LOGON_WITH_PROFILE,
            file.as_ptr(),
            line.as_mut_ptr(),
            0,
            null(),
            dir.as_ptr(),
            &start,
            &mut info,
        ))?;
        drop((Owned(info.hProcess), Owned(info.hThread)));
    }
    Ok(())
}

#[cfg(not(windows))]
pub(crate) fn shell_start(_: &str, _: &Path, _: &str) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}

#[cfg(not(windows))]
pub(crate) fn start_as_user(_: &Path, _: &str) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}

/// Starts this program again with administrator rights (the UAC prompt). The caller exits
/// after `Ok`. Windows only.
#[cfg(windows)]
pub fn relaunch_elevated() -> io::Result<()> {
    shell_start("runas", &std::env::current_exe()?, "")
        .map_err(|_| io::Error::other("the administrator prompt was cancelled or failed"))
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
                .all(|t| !t.contains(['/', '\\']) && !t.starts_with('.')));
        }
    }

    #[test]
    fn the_component_store_never_loses_the_way_back() {
        assert!(!DISM.iter().any(|a| a.eq_ignore_ascii_case("/ResetBase")));
        assert!(!SPECS.iter().any(|s| s.tail.contains(&"WinSxS")));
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

    /// Starts a real program two times. Run it with administrator rights to prove that the
    /// second one does not have them: `cargo test -p aegis-providers starts_a -- --ignored`.
    #[cfg(windows)]
    #[test]
    #[ignore = "opens windows and needs administrator rights"]
    fn starts_a_program_with_and_without_the_rights_of_aegis() {
        let dir = std::env::temp_dir().join(format!("aegis start {}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let cmd = PathBuf::from(std::env::var_os("ComSpec").unwrap());
        let groups = |name: &str| {
            let out = dir.join(name);
            for _ in 0..100 {
                std::thread::sleep(std::time::Duration::from_millis(100));
                // The text is in the code page of the console, not in UTF-8.
                let s = std::fs::read(&out).unwrap_or_default();
                let s = String::from_utf8_lossy(&s).into_owned();
                if s.contains("S-1-16-") {
                    return s;
                }
            }
            panic!("{name} did not start");
        };
        let args = |name: &str| {
            let out = dir.join(name);
            format!(
                "/d /c \"%SystemRoot%\\System32\\whoami.exe /groups > \"{}\"\"",
                out.display()
            )
        };
        shell_start("open", &cmd, &args("a.txt")).unwrap();
        assert_eq!(groups("a.txt").contains("S-1-16-12288"), is_elevated());
        assert!(is_elevated(), "start this test with administrator rights");
        start_as_user(&cmd, &args("b.txt")).unwrap();
        assert!(groups("b.txt").contains("S-1-16-8192"), "medium rights");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
