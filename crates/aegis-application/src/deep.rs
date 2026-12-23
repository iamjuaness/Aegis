//! Deep findings: things in the user's folders that the catalog cannot list. They are build
//! and dependency folders of projects (`target`, `node_modules`), old items in Downloads and
//! large files that nobody changed for a long time. In AppData, they are only the web caches,
//! crash reports and update installers that many applications (Chromium, Electron, WebView2)
//! keep with the same layout.
//!
//! Data of removed programs has its own module, `leftover`.
//!
//! The detection reads the scan tree only. A cleanup checks the same facts again on disk
//! (`check`): a path that does not fit a rule now is denied. Nothing here changes a file.
use crate::intelligence::{Evidence, Finding};
use aegis_analyzer::Tree;
use aegis_core::SafetyClass;
use aegis_rules::{Env, Kind, Method, Risk, Text};
use aegis_scanner::EntryKind;
use aegis_security::DenyReason;
use std::{collections::HashSet, path::Path};

/// Rule ids of this module start with this text.
pub const PREFIX: &str = "deep.";
const VERSION: u32 = 1;
const DAY: u64 = 86_400;
const DOWNLOAD: &str = "deep.download";
const OLD_FILE: &str = "deep.old-file";
/// An item in Downloads is old after this many days without a change.
pub const DOWNLOAD_IDLE_DAYS: u32 = 60;
const DOWNLOAD_MIN_BYTES: u64 = 1 << 20;
/// A file is large and old after these limits.
pub const OLD_FILE_IDLE_DAYS: u32 = 180;
pub const OLD_FILE_MIN_BYTES: u64 = 100 << 20;
/// The list of one rule shows at most this many items (the largest first).
const MAX_ITEMS: usize = 200;

struct Artifact {
    id: &'static str,
    dir: &'static str,
    /// A sibling file name, `*.ext` for a sibling extension or `/name` for a file inside the
    /// folder. One match is enough. No marker: the folder name alone is enough.
    markers: &'static [&'static str],
    en: &'static str,
    es: &'static str,
}

const fn art(
    id: &'static str,
    dir: &'static str,
    markers: &'static [&'static str],
    en: &'static str,
    es: &'static str,
) -> Artifact {
    Artifact {
        id,
        dir,
        markers,
        en,
        es,
    }
}

const GRADLE: &[&str] = &["build.gradle", "build.gradle.kts", "settings.gradle"];
const ARTIFACTS: &[Artifact] = &[
    art(
        "deep.artifact.target",
        "target",
        &["Cargo.toml"],
        "Rust build output",
        "Compilación de Rust",
    ),
    art(
        "deep.artifact.node-modules",
        "node_modules",
        &["package.json"],
        "Node.js dependencies",
        "Dependencias de Node.js",
    ),
    art(
        "deep.artifact.next",
        ".next",
        &["package.json"],
        "Next.js build output",
        "Compilación de Next.js",
    ),
    art(
        "deep.artifact.nuxt",
        ".nuxt",
        &["package.json"],
        "Nuxt build output",
        "Compilación de Nuxt",
    ),
    art(
        "deep.artifact.svelte-kit",
        ".svelte-kit",
        &["package.json"],
        "SvelteKit build output",
        "Compilación de SvelteKit",
    ),
    art(
        "deep.artifact.angular",
        ".angular",
        &["package.json"],
        "Angular cache",
        "Caché de Angular",
    ),
    art(
        "deep.artifact.turbo",
        ".turbo",
        &["package.json"],
        "Turborepo cache",
        "Caché de Turborepo",
    ),
    art(
        "deep.artifact.parcel",
        ".parcel-cache",
        &["package.json"],
        "Parcel cache",
        "Caché de Parcel",
    ),
    art(
        "deep.artifact.dist",
        "dist",
        &["package.json"],
        "JavaScript build output",
        "Compilación de JavaScript",
    ),
    art(
        "deep.artifact.gradle",
        ".gradle",
        GRADLE,
        "Gradle project cache",
        "Caché de proyecto Gradle",
    ),
    art(
        "deep.artifact.build",
        "build",
        &[
            "build.gradle",
            "build.gradle.kts",
            "CMakeLists.txt",
            "pubspec.yaml",
        ],
        "Build output",
        "Compilación",
    ),
    art(
        "deep.artifact.dart-tool",
        ".dart_tool",
        &["pubspec.yaml"],
        "Dart tool cache",
        "Caché de herramientas de Dart",
    ),
    art(
        "deep.artifact.pods",
        "Pods",
        &["Podfile"],
        "CocoaPods dependencies",
        "Dependencias de CocoaPods",
    ),
    art(
        "deep.artifact.dotnet-bin",
        "bin",
        &["*.csproj", "*.fsproj", "*.vbproj"],
        ".NET build output",
        "Compilación de .NET",
    ),
    art(
        "deep.artifact.dotnet-obj",
        "obj",
        &["*.csproj", "*.fsproj", "*.vbproj"],
        ".NET intermediate files",
        "Archivos intermedios de .NET",
    ),
    art(
        "deep.artifact.venv",
        ".venv",
        &["/pyvenv.cfg"],
        "Python virtual environment",
        "Entorno virtual de Python",
    ),
    art(
        "deep.artifact.venv-plain",
        "venv",
        &["/pyvenv.cfg"],
        "Python virtual environment",
        "Entorno virtual de Python",
    ),
    art(
        "deep.artifact.tox",
        ".tox",
        &[],
        "tox environments",
        "Entornos de tox",
    ),
    art(
        "deep.artifact.mypy",
        ".mypy_cache",
        &[],
        "mypy cache",
        "Caché de mypy",
    ),
    art(
        "deep.artifact.pytest",
        ".pytest_cache",
        &[],
        "pytest cache",
        "Caché de pytest",
    ),
    art(
        "deep.artifact.ruff",
        ".ruff_cache",
        &[],
        "Ruff cache",
        "Caché de Ruff",
    ),
];

/// Rule ids of application caches start with this text.
const APP_CACHE: &str = "deep.app-cache.";
/// Smaller application caches are left out: there are many, and the gain is small.
const APP_CACHE_MIN_BYTES: u64 = 10 << 20;
/// It can hold offline data of a web site, so a person must select it.
const WEB_STORAGE: &str = "deep.app-cache.web-storage";
const GPU: (&str, &[&str], &str, &str) = (
    "deep.app-cache.gpu",
    &["/data_0"],
    "Graphics cache",
    "Caché gráfica",
);

const fn gpu(dir: &'static str) -> Artifact {
    art(GPU.0, dir, GPU.1, GPU.2, GPU.3)
}

/// Folders in AppData. Each one needs a marker, because `Cache` or `logs` alone proves nothing.
const APP_CACHES: &[Artifact] = &[
    art(
        "deep.app-cache.web",
        "Cache",
        &["/Cache_Data"],
        "Web cache",
        "Caché web",
    ),
    art(
        "deep.app-cache.code",
        "Code Cache",
        &["/js", "/wasm"],
        "Compiled script cache",
        "Caché de scripts compilados",
    ),
    gpu("GPUCache"),
    gpu("DawnCache"),
    gpu("DawnGraphiteCache"),
    gpu("DawnWebGPUCache"),
    gpu("GraphiteDawnCache"),
    gpu("GrShaderCache"),
    gpu("ShaderCache"),
    art(
        "deep.app-cache.editor",
        "CachedData",
        &["Code Cache"],
        "Compiled editor code",
        "Código compilado del editor",
    ),
    art(
        "deep.app-cache.extensions",
        "CachedExtensionVSIXs",
        &["Code Cache"],
        "Downloaded extension packages",
        "Paquetes de extensiones descargados",
    ),
    art(
        "deep.app-cache.components",
        "component_crx_cache",
        &["Local State"],
        "Browser component packages",
        "Paquetes de componentes del navegador",
    ),
    art(
        "deep.app-cache.crash-reports",
        "Crashpad",
        &["/reports"],
        "Crash reports",
        "Informes de fallos",
    ),
    art(
        "deep.app-cache.logs",
        "logs",
        &["Code Cache"],
        "Application logs",
        "Registros de la aplicación",
    ),
    art(
        "deep.app-cache.updater",
        "*-updater",
        &["/installer.exe", "/pending"],
        "Downloaded update installer",
        "Instalador de actualización descargado",
    ),
    art(
        WEB_STORAGE,
        "CacheStorage",
        &["ScriptCache"],
        "Offline data of web pages",
        "Datos sin conexión de páginas web",
    ),
];

fn same_name(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// The folder name fits: the same name, or the same end for `*-end`.
fn fits_dir(a: &Artifact, name: &str) -> bool {
    match a.dir.strip_prefix('*') {
        Some(end) => name.to_ascii_lowercase().ends_with(end),
        None => same_name(a.dir, name),
    }
}

/// The marker that shows a project, or None when the folder does not look like a build folder.
/// `siblings` are the names next to the folder, `own` the names inside it.
fn marker<'a>(a: &'a Artifact, siblings: &[&str], own: &[&str]) -> Option<&'a str> {
    if a.markers.is_empty() {
        return Some("");
    }
    a.markers.iter().copied().find(|m| {
        if let Some(ext) = m.strip_prefix("*.") {
            siblings.iter().any(|s| {
                s.rsplit_once('.')
                    .is_some_and(|(_, e)| e.eq_ignore_ascii_case(ext))
            })
        } else if let Some(name) = m.strip_prefix('/') {
            own.iter().any(|s| same_name(s, name))
        } else {
            siblings.iter().any(|s| same_name(s, m))
        }
    })
}

fn days_since(now: u64, then: u32) -> Option<u32> {
    (then > 0).then(|| (now.saturating_sub(then as u64) / DAY).min(u32::MAX as u64) as u32)
}

#[derive(Clone, Copy, PartialEq)]
enum Zone {
    /// Not in the user's home folder.
    Out,
    /// The home folder itself.
    HomeRoot,
    /// Direct children of the home folder.
    HomeTop,
    Home,
    /// Children of the Downloads folder.
    Downloads,
    /// Below AppData: only application caches.
    AppData,
}

#[derive(Clone, Copy)]
struct St {
    zone: Zone,
    /// The folder that holds the entry.
    parent: u32,
    /// Inside a folder that a cloud service syncs: a removal here removes it in the cloud.
    sync: bool,
}

fn finding(
    tree: &Tree,
    id: u32,
    rule: &str,
    (name, reason): (Text, Text),
    safety: SafetyClass,
    (allocated, files): (u64, u32),
    evidence: Vec<Evidence>,
) -> Option<Finding> {
    let artifact = rule.starts_with("deep.artifact.") || rule.starts_with(APP_CACHE);
    Some(Finding {
        node: id,
        path: tree.path(id)?,
        rule: rule.into(),
        rule_version: VERSION,
        provider: "deep".into(),
        kind: if artifact {
            Kind::Cache
        } else {
            Kind::Residual
        },
        safety,
        risk: if artifact && safety != SafetyClass::Review {
            Risk::Low
        } else {
            Risk::Medium
        },
        method: if artifact {
            Method::DirectDelete
        } else {
            Method::Quarantine
        },
        confidence: if artifact { 90 } else { 70 },
        app: None,
        name,
        reason,
        allocated,
        files,
        reclaimable: allocated,
        recommended: false,
        project: None,
        evidence,
    })
}

/// The main folder of the project that holds the folder `id`: the nearest folder with `.git`,
/// or else the folder next to the project file. One repository can hold many packages.
fn project(tree: &Tree, env: &Env, id: u32) -> Option<std::path::PathBuf> {
    let home = env.dirs.get("home")?;
    let above = tree.ancestors(id)?;
    let above = &above[..above.len() - 1];
    // A repository of the home folder itself (settings files) is not a project.
    let below_home = |n: u32| {
        tree.path(n)
            .is_some_and(|p| !env.same(&p, home) && p.ancestors().any(|a| env.same(a, home)))
    };
    let repo = above
        .iter()
        .rev()
        .map(|(n, _)| *n)
        .take_while(|n| below_home(*n))
        .find(|n| tree.children(*n).any(|(_, name)| name == ".git"));
    tree.path(repo.or(above.last().map(|a| a.0))?)
}

fn text(en: &str, es: &str) -> Text {
    Text {
        en: en.into(),
        es: es.into(),
    }
}

/// The artifact of `list` that the folder `id` is, with the marker that shows it.
fn matched(
    tree: &Tree,
    list: &'static [Artifact],
    (id, name, parent): (u32, &str, u32),
) -> Option<(&'static Artifact, &'static str)> {
    let a = list.iter().find(|a| fits_dir(a, name))?;
    let sib: Vec<&str> = tree.children(parent).map(|(_, n)| n).collect();
    let own: Vec<&str> = tree.children(id).map(|(_, n)| n).collect();
    marker(a, &sib, &own).map(|m| (a, m))
}

/// Path components below the AppData folder of the user. None outside it.
fn below_app_data(env: &Env, p: &Path) -> Option<Vec<String>> {
    let home = env.dirs.get("home")?;
    let root = p.ancestors().find(|a| env.same(a, home))?;
    let mut rel = p
        .strip_prefix(root)
        .ok()?
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned());
    same_name(&rel.next()?, "AppData").then(|| rel.collect())
}

/// Folder name that shows the owner: `Local/Brave/...` gives `Brave`, and
/// `Local/Packages/1.WhatsApp_x/...` gives `1.WhatsApp`.
fn owner(env: &Env, p: &Path) -> String {
    let rel = below_app_data(env, p).unwrap_or_default();
    let store = rel.get(1).is_some_and(|n| same_name(n, "Packages"));
    let name = rel.get(if store { 2 } else { 1 });
    let name = name.map_or("AppData", |n| n.as_str());
    name.split(if store { '_' } else { '\0' })
        .next()
        .unwrap_or(name)
        .to_string()
}

/// True when an application holds the cache now. A Chromium program locks `lockfile` in its
/// data folder and the first files of its caches; an installer that runs is locked too.
#[cfg(windows)]
fn in_use(target: &Path) -> bool {
    use std::os::windows::fs::OpenOptionsExt;
    const SHARING_VIOLATION: i32 = 32;
    let held = |p: &Path| {
        std::fs::File::options()
            .read(true)
            .share_mode(0)
            .open(p)
            .is_err_and(|e| e.raw_os_error() == Some(SHARING_VIOLATION))
    };
    let mut files = vec![
        target.join("index"),
        target.join("data_0"),
        target.join("Cache_Data").join("data_0"),
        target.join("installer.exe"),
    ];
    // Deepest layout: `<data>/<profile>/Storage/ext/<id>/def/GPUCache`.
    for a in target.ancestors().skip(1).take(7) {
        files.push(a.join("lockfile"));
        files.push(a.join("GPUCache").join("data_0"));
        files.push(a.join("Cache").join("Cache_Data").join("data_0"));
    }
    files.iter().any(|p| held(p))
}

#[cfg(not(windows))]
fn in_use(_: &Path) -> bool {
    false // Only Windows has AppData.
}

/// Deep findings for the tree. `now` is the time in seconds since the Unix epoch. `skip`
/// holds folders that already are a finding as a whole.
pub fn detect(tree: &Tree, env: &Env, skip: &HashSet<u32>, now: u64) -> Vec<Finding> {
    let Some(home) = env.dirs.get("home") else {
        return Vec::new();
    };
    let Some(home_name) = home.file_name().and_then(|n| n.to_str()) else {
        return Vec::new();
    };
    let (mut artifacts, mut downloads, mut old) = (Vec::new(), Vec::new(), Vec::new());
    let init = St {
        zone: Zone::Out,
        parent: u32::MAX,
        sync: false,
    };
    tree.walk(&init, |id, name, st| {
        let (kind, allocated, files) = tree.brief(id)?;
        let child = |zone, sync| Some(St { zone, parent: id, sync });
        match st.zone {
            Zone::Out => {
                // The home folder, or a scan root inside it.
                if kind == EntryKind::Dir && (st.parent == u32::MAX || same_name(name, home_name)) {
                    if let Some(p) = tree.path(id) {
                        if env.same(&p, home) {
                            return child(Zone::HomeRoot, false);
                        }
                        if st.parent == u32::MAX {
                            if let Some(rel) = p.ancestors().find(|a| env.same(a, home)).and_then(|a| p.strip_prefix(a).ok()) {
                                let first = rel.components().next().map(|c| c.as_os_str().to_string_lossy());
                                let first = first.as_deref().unwrap_or("");
                                if same_name(first, "AppData") {
                                    return child(Zone::AppData, false);
                                }
                                if first.starts_with('.') {
                                    return None;
                                }
                                let zone = if same_name(first, "Downloads") && rel.components().count() == 1 {
                                    Zone::Downloads
                                } else {
                                    Zone::Home
                                };
                                return child(zone, false);
                            }
                        }
                    }
                }
                child(Zone::Out, false)
            }
            Zone::HomeRoot | Zone::HomeTop | Zone::Home => {
                if st.zone == Zone::HomeRoot && kind == EntryKind::Dir && same_name(name, "AppData") {
                    return child(Zone::AppData, false);
                }
                // Hidden folders hold tool data: the catalog covers them.
                if kind == EntryKind::Dir && (name.starts_with('.') || same_name(name, "AppData")) {
                    return None;
                }
                let sync = st.sync
                    || ["OneDrive", "Dropbox", "Google Drive"]
                        .iter()
                        .any(|s| name.starts_with(s));
                if st.zone == Zone::HomeRoot && kind == EntryKind::Dir && same_name(name, "Downloads") {
                    return child(Zone::Downloads, false);
                }
                if kind == EntryKind::Dir {
                    if let Some((a, m)) = matched(tree, ARTIFACTS, (id, name, st.parent)) {
                            if allocated > 0 {
                                let last = tree.modified(id).max(tree.modified(st.parent));
                                let mut ev = Vec::new();
                                if !m.is_empty() {
                                    ev.push(Evidence::Project { marker: m.trim_start_matches('/').into() });
                                }
                                if let Some(days) = days_since(now, last) {
                                    ev.push(Evidence::Idle { days });
                                }
                                let found = finding(
                                    tree,
                                    id,
                                    a.id,
                                    (
                                        text(&format!("{} ({})", a.en, a.dir), &format!("{} ({})", a.es, a.dir)),
                                        text(
                                            "The tools of the project create these files again when you build or install the project.",
                                            "Las herramientas del proyecto crean estos archivos de nuevo cuando compilas o instalas el proyecto.",
                                        ),
                                    ),
                                    SafetyClass::Conditional,
                                    (allocated, files),
                                    ev,
                                );
                                artifacts.extend(found.map(|f| Finding { project: project(tree, env, id), ..f }));
                            }
                            return None;
                    }
                }
                if kind == EntryKind::File && !sync && allocated >= OLD_FILE_MIN_BYTES {
                    if let Some(days) = days_since(now, tree.modified(id)).filter(|d| *d >= OLD_FILE_IDLE_DAYS) {
                        old.push((allocated, id, files, days));
                    }
                }
                child(
                    if st.zone == Zone::HomeRoot { Zone::HomeTop } else { Zone::Home },
                    sync,
                )
            }
            Zone::Downloads => {
                if allocated >= DOWNLOAD_MIN_BYTES {
                    if let Some(days) = days_since(now, tree.modified(id)).filter(|d| *d >= DOWNLOAD_IDLE_DAYS) {
                        downloads.push((allocated, id, files, days));
                    }
                }
                None
            }
            Zone::AppData => {
                // The data and the quarantine of Aegis stay out.
                if kind != EntryKind::Dir || skip.contains(&id) || same_name(name, "Aegis") || same_name(name, "app.aegis.desktop") {
                    return None;
                }
                let Some((a, _)) = matched(tree, APP_CACHES, (id, name, st.parent)) else {
                    return child(Zone::AppData, false);
                };
                if allocated >= APP_CACHE_MIN_BYTES {
                    let app = owner(env, &tree.path(id)?);
                    let web = a.id == WEB_STORAGE;
                    let mut ev = vec![Evidence::Location { pattern: format!("AppData/**/{}", a.dir) }];
                    ev.extend(days_since(now, tree.modified(id)).map(|days| Evidence::Idle { days }));
                    artifacts.extend(finding(
                        tree,
                        id,
                        a.id,
                        (
                            text(&format!("{app}: {}", a.en), &format!("{app}: {}", a.es)),
                            if web {
                                text(
                                    "Copies of web pages for use without a connection. Most applications download them again, but a page can keep its own offline data here.",
                                    "Copias de páginas web para usarlas sin conexión. Casi todas las aplicaciones las descargan de nuevo, pero una página puede guardar aquí sus datos sin conexión.",
                                )
                            } else {
                                text(
                                    "The application creates or downloads this data again when it needs it. Your settings, accounts and documents are not here. Close the application first.",
                                    "La aplicación crea o descarga estos datos de nuevo cuando los necesita. Tus ajustes, cuentas y documentos no están aquí. Cierra la aplicación antes.",
                                )
                            },
                        ),
                        if web { SafetyClass::Review } else { SafetyClass::Conditional },
                        (allocated, files),
                        ev,
                    ));
                }
                None
            }
        }
    });
    let mut out = artifacts;
    let top = |mut v: Vec<(u64, u32, u32, u32)>| {
        v.sort_by_key(|a| std::cmp::Reverse(a.0));
        v.truncate(MAX_ITEMS);
        v
    };
    for (allocated, id, files, days) in top(downloads) {
        out.extend(finding(
            tree,
            id,
            DOWNLOAD,
            (
                text("Old download", "Descarga antigua"),
                text(
                    "An item in your Downloads folder that nobody changed for a long time. Aegis moves it to quarantine, and you can restore it.",
                    "Un elemento de tu carpeta Descargas que nadie cambió desde hace mucho tiempo. Aegis lo mueve a cuarentena y puedes restaurarlo.",
                ),
            ),
            SafetyClass::Conditional,
            (allocated, files),
            vec![Evidence::Idle { days }],
        ));
    }
    for (allocated, id, files, days) in top(old) {
        out.extend(finding(
            tree,
            id,
            OLD_FILE,
            (
                text("Large old file", "Archivo grande antiguo"),
                text(
                    "A large file that nobody changed for a long time. Aegis cannot know if you still need it: review it before you clean it.",
                    "Un archivo grande que nadie cambió desde hace mucho tiempo. Aegis no sabe si todavía lo necesitas: revísalo antes de limpiar.",
                ),
            ),
            SafetyClass::Review,
            (allocated, files),
            vec![Evidence::Idle { days }],
        ));
    }
    out
}

fn names(dir: &Path) -> Vec<String> {
    std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| e.file_name().into_string().ok())
                .collect()
        })
        .unwrap_or_default()
}

/// Checks on disk that `target` still fits its deep rule. The caller has done the common checks (inside the home
/// folder, no link, same identity).
pub fn check(
    env: &Env,
    target: &Path,
    rule: &str,
    version: u32,
    now: u64,
) -> Result<(), DenyReason> {
    use DenyReason::*;
    if version != VERSION {
        return Err(RuleChanged);
    }
    let home = env.dirs.get("home").ok_or(OutOfScope)?;
    let md = std::fs::symlink_metadata(target).map_err(|_| Missing)?;
    let name = target.file_name().and_then(|n| n.to_str()).ok_or(Unknown)?;
    let parent = target.parent().ok_or(Unknown)?;
    let idle = |min: u32| {
        let t = md
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs());
        // A time that Aegis cannot read counts as a recent change.
        (t > 0 && now.saturating_sub(t) / DAY >= min as u64)
            .then_some(())
            .ok_or(NotCleanable)
    };
    match rule {
        DOWNLOAD => {
            if !env.same(parent, &home.join("Downloads")) {
                return Err(RuleChanged);
            }
            idle(DOWNLOAD_IDLE_DAYS)
        }
        OLD_FILE => {
            let plain = aegis_security::plain(target);
            let rel = plain
                .strip_prefix(aegis_security::plain(home))
                .map_err(|_| OutOfScope)?;
            let hidden = rel.components().any(|c| {
                let c = c.as_os_str().to_string_lossy();
                c.starts_with('.') || same_name(&c, "AppData")
            });
            if hidden || !md.is_file() || md.len() < OLD_FILE_MIN_BYTES {
                return Err(RuleChanged);
            }
            idle(OLD_FILE_IDLE_DAYS)
        }
        _ => {
            let app_cache = rule.starts_with(APP_CACHE);
            let list = if app_cache { APP_CACHES } else { ARTIFACTS };
            // One rule can have many folder names.
            let a = list
                .iter()
                .find(|a| a.id == rule && fits_dir(a, name))
                .ok_or(RuleChanged)?;
            if !md.is_dir() || app_cache && below_app_data(env, target).is_none() {
                return Err(RuleChanged);
            }
            if app_cache && in_use(target) {
                return Err(AppRunning);
            }
            let sib = names(parent);
            let own = names(target);
            let sib: Vec<&str> = sib.iter().map(String::as_str).collect();
            let own: Vec<&str> = own.iter().map(String::as_str).collect();
            marker(a, &sib, &own).map(|_| ()).ok_or(RuleChanged)
        }
    }
}

#[cfg(test)]
mod tests;
