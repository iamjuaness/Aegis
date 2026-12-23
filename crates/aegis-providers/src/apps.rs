//! Programs on this computer, from the registry of Windows, the Microsoft Store, the program
//! folders, the Start menu, PATH and the running processes. `uninstall` starts the uninstaller
//! that the program registered in Windows. Aegis never deletes the files of a program.
//!
//! `Programs::knows` answers one question: can this folder name belong to a program that is
//! here? It says yes when it is not sure, because a wrong "no" shows data in use as left over.
// shortcut: only Windows has an inventory. On Linux the list is empty, so `knows` is always
// true; read the .desktop files and dpkg when Linux needs this view.
use serde::Serialize;
use std::{
    collections::HashSet,
    io,
    path::{Path, PathBuf},
    sync::Mutex,
};

/// How Windows removes a program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Uninstall {
    Run {
        exe: PathBuf,
        args: String,
        /// Any program can write this entry, so it never gets administrator rights from Aegis.
        user: bool,
    },
    /// Full name of a package of the Microsoft Store.
    Store(String),
}

/// Programs whose uninstaller Aegis started. When one is not here any more, the list still
/// shows it, so that the user can remove its data.
static STARTED: Mutex<Vec<Program>> = Mutex::new(Vec::new());

#[derive(Debug, Clone, Default, Serialize)]
pub struct Program {
    /// Place of the entry in the registry. It selects the program to uninstall.
    pub id: String,
    pub name: String,
    pub version: String,
    pub publisher: String,
    /// It comes from the Microsoft Store.
    pub store: bool,
    /// Folder of the program, when Windows knows it and it is not a shared folder.
    pub path: Option<PathBuf>,
    /// Size that the installer declared, in bytes.
    pub declared: Option<u64>,
    /// None when Windows gives no command, or when the program must stay.
    #[serde(skip)]
    pub uninstall: Option<Uninstall>,
    /// Aegis uninstalled it in this session. Only its data can still be here.
    pub gone: bool,
    /// Names that the data folders of the program can have, normalized.
    #[serde(skip)]
    pub ids: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Programs {
    /// Programs that the user sees, by name.
    pub list: Vec<Program>,
    names: HashSet<String>,
    words: HashSet<String>,
}

/// Words that say nothing about the owner of a folder.
const COMMON: &[&str] = &[
    "appdata",
    "application",
    "applications",
    "apps",
    "audio",
    "client",
    "cloud",
    "common",
    "control",
    "corp",
    "corporation",
    "data",
    "desktop",
    "driver",
    "drivers",
    "editor",
    "engine",
    "files",
    "games",
    "global",
    "group",
    "home",
    "install",
    "installer",
    "international",
    "launcher",
    "limited",
    "local",
    "manager",
    "media",
    "mobile",
    "package",
    "player",
    "program",
    "programdata",
    "programfiles",
    "programfilesx86",
    "programs",
    "project",
    "roaming",
    "runtime",
    "security",
    "server",
    "service",
    "services",
    "setup",
    "software",
    "studio",
    "support",
    "system",
    "system32",
    "team",
    "technologies",
    "technology",
    "tools",
    "uninst",
    "uninstall",
    "uninstaller",
    "update",
    "updater",
    "users",
    "version",
    "video",
    "windows",
];

/// Lowercase letters and digits only: `Avast Software` and `avast-software` are the same.
pub fn norm(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// True for a normalized name that says nothing about an owner, for example `windows`.
pub fn common(n: &str) -> bool {
    COMMON.binary_search(&n).is_ok()
}

fn words(s: &str) -> impl Iterator<Item = String> + '_ {
    s.split(|c: char| !c.is_alphanumeric())
        .map(str::to_lowercase)
        .filter(|w| w.chars().count() >= 4 && !w.chars().all(|c| c.is_ascii_digit()) && !common(w))
}

/// The name without its version: `7-Zip 26.02 (x64)` gives `7-Zip`.
pub fn short_name(name: &str) -> &str {
    let name = name.split('(').next().unwrap_or(name).trim();
    let mut end = name.len();
    for (at, word) in name.split(' ').scan(0, |at, w| {
        let here = *at;
        *at += w.len() + 1;
        Some((here, w))
    }) {
        let digits = word.trim_start_matches(['v', 'V']);
        if at > 0 && digits.starts_with(|c: char| c.is_ascii_digit()) {
            end = at;
            break;
        }
    }
    name[..end].trim_end_matches([' ', '-'])
}

impl Programs {
    /// Adds a name that proves that a program is here.
    pub fn add(&mut self, name: &str) {
        for n in [norm(name), norm(short_name(name))] {
            if n.chars().count() >= 3 && !common(&n) {
                self.names.insert(n);
            }
        }
        self.words.extend(words(name));
    }

    /// True when a program that is here has exactly this name.
    pub fn exact(&self, name: &str) -> bool {
        self.names.contains(&norm(name))
    }

    /// True when a program that is here can own a folder with this name. Also true without an
    /// inventory: then nothing can prove that a program is gone.
    pub fn knows(&self, folder: &str) -> bool {
        let f = norm(folder);
        if self.list.is_empty() || f.chars().count() < 4 || common(&f) {
            return true;
        }
        self.names
            .iter()
            .any(|k| k.contains(&f) || k.chars().count() >= 4 && f.contains(k.as_str()))
            || self
                .words
                .iter()
                .any(|w| w.chars().count() >= 5 && f.contains(w.as_str()))
            || words(folder).any(|w| self.words.contains(&w))
            // Names of three letters, as in `vlc-cache`, need a complete word.
            || folder
                .split(|c: char| !c.is_alphanumeric())
                .any(|w| w.chars().count() == 3 && self.exact(w))
    }

    /// Adds a program to the list. The same name and version count once.
    pub fn push(&mut self, mut p: Program) {
        self.add(&p.name);
        self.add(&p.publisher);
        p.ids.push(norm(short_name(&p.name)));
        p.ids.retain(|i| i.chars().count() >= 2 && !common(i));
        p.ids.sort();
        p.ids.dedup();
        match self
            .list
            .iter_mut()
            .find(|o| o.name == p.name && o.version == p.version && o.store == p.store)
        {
            Some(o) => {
                o.path = o.path.take().or(p.path);
                o.declared = o.declared.or(p.declared);
                if o.uninstall.is_none() && p.uninstall.is_some() {
                    (o.id, o.uninstall) = (p.id, p.uninstall);
                }
                o.ids.append(&mut p.ids);
            }
            None => self.list.push(p),
        }
    }

    fn add_gone(&mut self, started: &[Program]) {
        for p in started {
            if !self.list.iter().any(|o| o.id == p.id || o.name == p.name) {
                self.list.push(Program {
                    gone: true,
                    uninstall: None,
                    path: None,
                    declared: None,
                    ..p.clone()
                });
            }
        }
    }

    /// The programs of this computer now.
    pub fn native() -> Programs {
        #[cfg(windows)]
        let mut out = native::read();
        #[cfg(not(windows))]
        let mut out = Programs::default();
        let started = STARTED.lock().unwrap_or_else(|e| e.into_inner());
        out.add_gone(&started);
        out.list.sort_by_key(|p| p.name.to_lowercase());
        out
    }
}

/// Other programs can need this one: a runtime, a driver, a framework.
pub fn needed(name: &str) -> bool {
    let n = name.to_lowercase();
    [
        ".net",
        "chipset",
        "controlador",
        "directx",
        "driver",
        "framework",
        "redistributable",
        "runtime",
        "webview",
    ]
    .iter()
    .any(|w| n.contains(w))
}

/// Parts of Windows that the store delivers. Without them, Windows cannot install programs.
#[cfg(windows)]
const STORE_KEEP: &[&str] = &[
    "Microsoft.DesktopAppInstaller",
    "Microsoft.SecHealthUI",
    "Microsoft.StorePurchaseApp",
    "Microsoft.WindowsStore",
];

/// Splits the uninstall command of the registry in program and arguments. The path can have
/// spaces and no quotes. `is_file` says if a program exists.
#[cfg(any(windows, test))]
fn split(cmd: &str, is_file: impl Fn(&Path) -> bool) -> Option<(PathBuf, String)> {
    let cmd = cmd.trim();
    let (exe, args) = if let Some(rest) = cmd.strip_prefix('"') {
        rest.split_once('"')?
    } else {
        let low = cmd.to_ascii_lowercase();
        low.match_indices(".exe")
            .map(|(i, _)| cmd.split_at(i + 4))
            .find(|(exe, rest)| {
                (rest.is_empty() || rest.starts_with(' ')) && is_file(Path::new(exe))
            })?
    };
    let exe = PathBuf::from(exe);
    // A name without a folder could start another program with the same name.
    (exe.is_absolute() && is_file(&exe)).then(|| (exe, args.trim().to_string()))
}

/// Starts the uninstaller of the program and does not wait for it: it has its own window. Only
/// a package of the store ends here, because Windows removes it without a window.
pub fn uninstall(id: &str) -> io::Result<Program> {
    let p = Programs::native()
        .list
        .into_iter()
        .find(|p| p.id == id && p.uninstall.is_some())
        .ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, "this program has no uninstaller")
        })?;
    match p.uninstall.as_ref() {
        Some(Uninstall::Run { exe, args, user }) => {
            if *user && crate::system::is_elevated() {
                crate::system::start_as_user(exe, args)?;
            } else {
                crate::system::shell_start("open", exe, args)?;
            }
        }
        Some(Uninstall::Store(full)) => remove_package(full)?,
        None => unreachable!("the search needs an uninstaller"),
    }
    let mut started = STARTED.lock().unwrap_or_else(|e| e.into_inner());
    if !started.iter().any(|o| o.id == p.id) {
        started.push(p.clone());
    }
    Ok(p)
}

fn remove_package(full: &str) -> io::Result<()> {
    // The name goes into a command of PowerShell: only the characters of a package name.
    if !full
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "._-~".contains(c))
    {
        return Err(io::Error::other("the package name is not valid"));
    }
    let root = std::env::var_os("SystemRoot").ok_or(io::ErrorKind::NotFound)?;
    let exe = Path::new(&root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let cmd = [
        "powershell",
        "-NoProfile",
        "-NonInteractive",
        "-Command",
        &format!("$ErrorActionPreference='Stop'; Remove-AppxPackage -Package '{full}'"),
    ]
    .map(String::from);
    let run = crate::tool::run_exe(&exe, &cmd, std::time::Duration::from_secs(300))?;
    if run.success {
        Ok(())
    } else {
        Err(io::Error::other(run.output))
    }
}

#[cfg(windows)]
mod native {
    use super::*;
    use std::{ffi::OsStr, fs};
    use winreg::{enums::*, RegKey, HKEY};

    const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
    const STORE: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages";

    fn env(k: &str) -> Option<PathBuf> {
        std::env::var_os(k).map(PathBuf::from)
    }

    /// Path text of the registry: with quotes, with an icon number, or empty.
    fn path_of(text: &str) -> Option<PathBuf> {
        let t = text.trim().trim_matches('"');
        let t = t.rsplit_once(',').map_or(t, |(a, n)| {
            if n.trim_start_matches('-')
                .chars()
                .all(|c| c.is_ascii_digit())
            {
                a.trim_matches('"')
            } else {
                t
            }
        });
        let p = PathBuf::from(t.trim_end_matches('\\'));
        p.is_absolute().then_some(p)
    }

    fn low(p: &Path) -> PathBuf {
        PathBuf::from(p.to_string_lossy().to_lowercase())
    }

    fn in_windows(p: &Path) -> bool {
        env("SystemRoot").is_some_and(|w| low(p).starts_with(low(&w)))
    }

    /// A folder that belongs to one program. Shared folders and Windows are not.
    fn own_folder(p: PathBuf) -> Option<PathBuf> {
        let l = low(&p);
        let shared = [
            "ProgramFiles",
            "ProgramFiles(x86)",
            "ProgramData",
            "USERPROFILE",
            "LOCALAPPDATA",
            "APPDATA",
        ];
        let is_shared = shared
            .iter()
            .filter_map(|k| env(k))
            .any(|s| low(&s).starts_with(&l));
        // A web app of a browser has only its icon there, in the data of the browser.
        let web_app = l.components().any(|c| c.as_os_str() == "web applications");
        (!is_shared && !web_app && !in_windows(&p) && p.is_dir()).then_some(p)
    }

    fn stem(p: &Path) -> String {
        p.file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    }

    fn is_program(p: &Path) -> bool {
        p.extension().and_then(OsStr::to_str).is_some_and(|e| {
            ["exe", "cmd", "bat", "com", "ps1"]
                .iter()
                .any(|x| e.eq_ignore_ascii_case(x))
        })
    }

    fn list(dir: &Path) -> Vec<PathBuf> {
        fs::read_dir(dir)
            .map(|r| r.flatten().map(|e| e.path()).collect())
            .unwrap_or_default()
    }

    /// The command that removes a program. For an MSI package Aegis makes the command, because
    /// the one in the registry often opens the repair window.
    fn command(k: &RegKey, id: &str, user: bool) -> Option<Uninstall> {
        let number = |n: &str| k.get_value::<u32, _>(n).unwrap_or(0);
        if number("NoRemove") == 1 {
            return None;
        }
        let guid = id.len() == 38
            && id.starts_with('{')
            && id.ends_with('}')
            && id[1..37].chars().all(|c| c.is_ascii_hexdigit() || c == '-');
        let (exe, args) = if number("WindowsInstaller") == 1 && guid {
            let exe = env("SystemRoot")?.join(r"System32\msiexec.exe");
            (exe, format!("/X{id}"))
        } else {
            let text: String = k.get_value("UninstallString").ok()?;
            split(&text, Path::is_file)?
        };
        Some(Uninstall::Run { exe, args, user })
    }

    fn installers(out: &mut Programs, hive: HKEY, view: u32) {
        let Ok(root) = RegKey::predef(hive).open_subkey_with_flags(UNINSTALL, KEY_READ | view)
        else {
            return;
        };
        for id in root.enum_keys().flatten() {
            let Ok(k) = root.open_subkey_with_flags(&id, KEY_READ | view) else {
                continue;
            };
            let text = |n: &str| k.get_value::<String, _>(n).unwrap_or_default();
            let (name, icon) = (text("DisplayName"), text("DisplayIcon"));
            let folder = text("InstallLocation");
            // The hidden entries count too: they prove that a program is here.
            let key = if id.starts_with('{') { "" } else { id.as_str() };
            out.add(&name);
            out.add(key);
            out.add(&text("Publisher"));
            for t in [&folder, &icon, &text("UninstallString")] {
                for part in t.split(['\\', '/', '"', ',']) {
                    out.add(part.trim_end_matches(".exe").trim_end_matches(".ico"));
                }
            }
            let hidden = k.get_value::<u32, _>("SystemComponent").unwrap_or(0) == 1
                || !text("ParentKeyName").is_empty()
                || !text("ReleaseType").is_empty();
            if name.trim().is_empty() || hidden {
                continue;
            }
            let icon = path_of(&icon);
            let path = path_of(&folder).and_then(own_folder).or_else(|| {
                icon.as_ref()?
                    .parent()
                    .map(Path::to_path_buf)
                    .and_then(own_folder)
            });
            let mut ids = vec![norm(key)];
            ids.extend(icon.filter(|p| is_program(p)).map(|p| norm(&stem(&p))));
            if let Some(p) = &path {
                ids.extend(p.file_name().map(|n| norm(&n.to_string_lossy())));
                for f in list(p).iter().filter(|f| is_program(f)) {
                    out.add(&stem(f));
                }
            }
            let user = hive == HKEY_CURRENT_USER;
            out.push(Program {
                id: format!("{}{view:x}\\{id}", if user { "user" } else { "machine" }),
                // The uninstaller of Aegis would close Aegis: the user starts it in Windows.
                uninstall: command(&k, &id, user).filter(|_| name != "Aegis"),
                gone: false,
                version: text("DisplayVersion"),
                publisher: text("Publisher"),
                store: false,
                path,
                declared: k
                    .get_value::<u32, _>("EstimatedSize")
                    .ok()
                    .filter(|s| *s > 0)
                    .map(|s| u64::from(s) << 10),
                name,
                ids,
            });
        }
    }

    /// Text of a resource of a store package, for example `@{...?ms-resource://...}`.
    fn resource(text: &str) -> Option<String> {
        use windows_sys::Win32::UI::Shell::SHLoadIndirectString;
        let src: Vec<u16> = text.encode_utf16().chain([0]).collect();
        let mut buf = [0u16; 512];
        // SAFETY: `src` ends in NUL, and the length of `buf` is the one of the array.
        let r = unsafe {
            SHLoadIndirectString(
                src.as_ptr(),
                buf.as_mut_ptr(),
                buf.len() as u32,
                std::ptr::null(),
            )
        };
        let end = buf.iter().position(|c| *c == 0)?;
        (r == 0 && end > 0).then(|| String::from_utf16_lossy(&buf[..end]))
    }

    fn store(out: &mut Programs) {
        let Ok(root) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(STORE) else {
            return;
        };
        for full in root.enum_keys().flatten() {
            // Name_Version_Architecture_Resource_Publisher
            let part: Vec<&str> = full.split('_').collect();
            let [package, version, .., publisher] = part[..] else {
                continue;
            };
            out.add(package);
            let Ok(k) = root.open_subkey(&full) else {
                continue;
            };
            let folder: String = k.get_value("PackageRootFolder").unwrap_or_default();
            // A package without an application key is a library or a language. The ones in
            // the Windows folder are parts of Windows.
            let part_of_windows =
                package.starts_with("MicrosoftWindows.") || in_windows(Path::new(&folder));
            if k.enum_keys().next().is_none() || part_of_windows {
                continue;
            }
            let shown: String = k.get_value("DisplayName").unwrap_or_default();
            let name = if shown.starts_with("@{") {
                resource(&shown)
            } else if let Some(key) = shown.strip_prefix("ms-resource:") {
                let key = key.trim_start_matches('/');
                [
                    format!("@{{{full}?ms-resource://{package}/Resources/{key}}}"),
                    format!("@{{{full}?ms-resource://{package}/{key}}}"),
                    format!("@{{{full}?ms-resource://{key}}}"),
                ]
                .iter()
                .find_map(|r| resource(r))
            } else {
                Some(shown).filter(|s| !s.is_empty())
            };
            out.push(Program {
                id: format!("store\\{full}"),
                uninstall: (!STORE_KEEP.contains(&package)).then(|| Uninstall::Store(full.clone())),
                gone: false,
                name: name
                    .unwrap_or_else(|| package.rsplit('.').next().unwrap_or(package).to_string()),
                version: version.into(),
                // The package gives only a code for the publisher.
                publisher: String::new(),
                store: true,
                path: Some(PathBuf::from(folder)).filter(|p| p.is_absolute()),
                declared: None,
                ids: vec![norm(&format!("{package}_{publisher}"))],
            });
        }
    }

    pub fn read() -> Programs {
        let mut out = Programs::default();
        installers(&mut out, HKEY_LOCAL_MACHINE, KEY_WOW64_64KEY);
        installers(&mut out, HKEY_LOCAL_MACHINE, KEY_WOW64_32KEY);
        installers(&mut out, HKEY_CURRENT_USER, 0);
        store(&mut out);
        // Programs without an installer: their folder, their shortcut or their command.
        let local = env("LOCALAPPDATA").map(|l| l.join("Programs"));
        for dir in [env("ProgramFiles"), env("ProgramFiles(x86)"), local]
            .into_iter()
            .flatten()
        {
            for p in list(&dir).into_iter().filter(|p| p.is_dir()) {
                out.add(&p.file_name().unwrap_or_default().to_string_lossy());
                for q in list(&p) {
                    out.add(&stem(&q));
                }
            }
        }
        for dir in [env("ProgramData"), env("APPDATA")].into_iter().flatten() {
            let mut open = vec![(dir.join(r"Microsoft\Windows\Start Menu\Programs"), 0)];
            while let Some((d, depth)) = open.pop() {
                for p in list(&d) {
                    out.add(&stem(&p));
                    if depth < 3 && p.is_dir() {
                        open.push((p, depth + 1));
                    }
                }
            }
        }
        for dir in std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()) {
            if dir.is_absolute() && !in_windows(&dir) {
                for p in list(&dir).iter().filter(|p| is_program(p)) {
                    out.add(&stem(p));
                }
            }
        }
        for p in aegis_platform::running_processes() {
            out.add(p.trim_end_matches(".exe"));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn programs() -> Programs {
        let mut p = Programs::default();
        p.push(Program {
            name: "Blender 4.2 (64-bit)".into(),
            publisher: "Blender Foundation".into(),
            ..Default::default()
        });
        p.push(Program {
            name: "Microsoft Visual Studio Code (User)".into(),
            publisher: "Microsoft Corporation".into(),
            ..Default::default()
        });
        p.add("vlc");
        p.add("setup");
        p
    }

    #[test]
    fn the_common_words_are_in_order() {
        assert!(COMMON.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn a_name_without_its_version() {
        for (a, b) in [
            ("7-Zip 26.02 (x64)", "7-Zip"),
            ("WizTree v4.34", "WizTree"),
            (
                "Paquete - Intel Net  (11/05/2020 12.19.1.32)",
                "Paquete - Intel Net",
            ),
            ("Python 3.12.4 (64-bit)", "Python"),
            ("Visor", "Visor"),
        ] {
            assert_eq!(short_name(a), b);
        }
    }

    #[test]
    fn knows_the_folders_of_programs_that_are_here() {
        let p = programs();
        for f in [
            "Blender Foundation",
            "blender",
            "Code",
            "org.blender.cache",
            "VLC",
            "vlc-cache",
            // Too short or too general: Aegis cannot say that it has no owner.
            "R",
            "Programs",
        ] {
            assert!(p.knows(f), "{f}");
        }
        for f in ["Avast Software", "BlueStacks", "XuanZhi9", "MySetupThing"] {
            assert!(!p.knows(f), "{f}");
        }
    }

    #[test]
    fn without_an_inventory_nothing_is_gone() {
        assert!(Programs::default().knows("Avast Software"));
    }

    #[test]
    fn the_same_program_counts_once() {
        let mut p = Programs::default();
        for path in [None, Some(PathBuf::from("/opt/tool"))] {
            p.push(Program {
                name: "Tool".into(),
                version: "1".into(),
                path,
                ..Default::default()
            });
        }
        assert_eq!(p.list.len(), 1);
        assert!(p.list[0].path.is_some());
    }

    #[test]
    fn splits_the_uninstall_command() {
        let dir = std::env::temp_dir();
        let exe = dir.join("My App").join("un.exe.dir").join("un ins.exe");
        let e = exe.to_str().unwrap();
        let is = |p: &Path| p == exe;
        let ok = |args: &str| Some((exe.clone(), args.to_string()));
        assert_eq!(split(&format!("\"{e}\"  /uninstall"), is), ok("/uninstall"));
        assert_eq!(split(&format!("{e} -u \"x y\""), is), ok("-u \"x y\""));
        assert_eq!(split(e, is), ok(""));
        // A program that is not there, a name without a folder, no program at all.
        assert_eq!(split(&format!("\"{e}\""), |_| false), None);
        assert_eq!(split("winget.exe uninstall x", |_| true), None);
        assert_eq!(split("winget uninstall x", |_| true), None);
        assert_eq!(split("", |_| true), None);
    }

    #[test]
    fn a_program_that_aegis_uninstalled_stays_in_the_list() {
        let p = |name: &str| Program {
            id: name.into(),
            name: name.into(),
            path: Some("/x".into()),
            ..Default::default()
        };
        let mut now = Programs::default();
        now.push(p("Here"));
        now.add_gone(&[p("Here"), p("Removed")]);
        let got: Vec<_> = now.list.iter().map(|p| (p.name.as_str(), p.gone)).collect();
        assert_eq!(got, [("Here", false), ("Removed", true)]);
        assert!(now.list[1].path.is_none());
    }

    #[test]
    fn a_package_name_cannot_hold_a_command() {
        for bad in ["a'; calc; '", "a b", "a\"", "$(x)"] {
            assert!(remove_package(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn an_unknown_program_is_refused() {
        assert!(uninstall("machine0\\nothing").is_err());
    }

    #[cfg(windows)]
    #[test]
    fn reads_the_programs_of_this_computer() {
        let p = Programs::native();
        assert!(!p.list.is_empty());
        assert!(p.list.iter().all(|x| !x.name.trim().is_empty()));
        assert!(p.knows("Microsoft"));
        let ids: HashSet<_> = p.list.iter().map(|x| &x.id).collect();
        assert_eq!(ids.len(), p.list.len(), "each program has its own id");
        for u in p.list.iter().filter_map(|x| x.uninstall.as_ref()) {
            if let Uninstall::Run { exe, .. } = u {
                assert!(exe.is_absolute() && exe.is_file(), "{exe:?}");
            }
        }
    }
}
