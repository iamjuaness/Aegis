//! Deterministic rule engine (spec 6.4). The built-in catalog is TOML in `rules/`, compiled
//! into the binary. A rule only classifies a location. It never authorizes a cleanup by
//! itself: that is the job of `aegis-security` (Stage 4).
use aegis_core::SafetyClass;
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    path::{Component, Path, PathBuf},
};

/// Version of the built-in catalog. Increase it when a rule file changes.
pub const CATALOG_VERSION: u32 = 3;

const FILES: &[(&str, &str)] = &[
    (
        "windows/system.toml",
        include_str!("../../../rules/windows/system.toml"),
    ),
    (
        "windows/apps.toml",
        include_str!("../../../rules/windows/apps.toml"),
    ),
    (
        "linux/system.toml",
        include_str!("../../../rules/linux/system.toml"),
    ),
    (
        "linux/apps.toml",
        include_str!("../../../rules/linux/apps.toml"),
    ),
    (
        "common/development.toml",
        include_str!("../../../rules/common/development.toml"),
    ),
];

/// Folders below the user's home. Only these can start the location of a cleanable rule.
const USER_DIRS: &[&str] = &[
    "home",
    "local_app_data",
    "app_data",
    "temp",
    "cache",
    "config",
    "data",
];
/// System folders. Only protected rules and application detection can use them.
const SYSTEM_DIRS: &[&str] = &[
    "windows",
    "program_files",
    "program_files_x86",
    "program_data",
    "system_drive",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Os {
    Windows,
    Linux,
    Any,
}

impl Os {
    pub fn current() -> Os {
        if cfg!(windows) {
            Os::Windows
        } else {
            Os::Linux
        }
    }
    fn fits(self, target: Os) -> bool {
        self == Os::Any || self == target
    }
}

/// Text in each language of the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Text {
    pub en: String,
    pub es: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Part of the operating system or of an installed program.
    Protected,
    /// Data that the application creates again when it needs it.
    Cache,
    Temporary,
    /// Data that an uninstalled application left behind.
    Residual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    None,
    Quarantine,
    DirectDelete,
    ProviderManaged,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Risk {
    Low,
    Medium,
    High,
}

/// Application state that a rule needs to be active.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum When {
    #[default]
    Any,
    Installed,
    Uninstalled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct App {
    pub id: String,
    pub name: String,
    pub os: Os,
    /// Files that prove the application is installed. Any one is sufficient.
    pub paths: Vec<String>,
    /// Process names, compared without case.
    #[serde(default)]
    pub processes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub id: String,
    pub version: u32,
    pub provider: String,
    pub os: Os,
    pub kind: Kind,
    pub safety: SafetyClass,
    pub risk: Risk,
    pub method: Method,
    /// 0..=100: how sure the rule is that the location holds only this kind of data.
    pub confidence: u8,
    #[serde(default)]
    pub app: Option<String>,
    #[serde(default)]
    pub when: When,
    /// The application must be closed before a cleanup.
    #[serde(default)]
    pub close_app: bool,
    /// Command of the tool that owns the location and cleans it itself: program name, then
    /// arguments. When the program is on this machine, the cleanup runs it instead of
    /// removing the files (spec, Stage 5: the own mechanism of the application first).
    #[serde(default)]
    pub command: Vec<String>,
    pub name: Text,
    pub reason: Text,
    /// Patterns: `{folder}/a/*/b`. `*` replaces exactly one path segment.
    pub locations: Vec<String>,
    /// Paths that must match. Tests check them.
    #[serde(default)]
    pub examples: Vec<String>,
    /// Paths that must not match. Tests check them.
    #[serde(default)]
    pub counter_examples: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RuleFile {
    #[serde(default)]
    app: Vec<App>,
    #[serde(default)]
    rule: Vec<Rule>,
}

#[derive(Debug, Clone)]
pub struct Catalog {
    pub version: u32,
    pub apps: Vec<App>,
    pub rules: Vec<Rule>,
}

impl Catalog {
    /// The catalog compiled into the binary, parsed and validated.
    pub fn builtin() -> Result<Catalog, String> {
        Catalog::parse(CATALOG_VERSION, FILES)
    }

    pub fn parse(version: u32, files: &[(&str, &str)]) -> Result<Catalog, String> {
        let mut c = Catalog {
            version,
            apps: Vec::new(),
            rules: Vec::new(),
        };
        for (name, text) in files {
            let f: RuleFile = toml::from_str(text).map_err(|e| format!("{name}: {e}"))?;
            c.apps.extend(f.app);
            c.rules.extend(f.rule);
        }
        let errors = c.validate();
        if errors.is_empty() {
            Ok(c)
        } else {
            Err(errors.join("\n"))
        }
    }

    /// Application ids are unique for each os.
    pub fn app(&self, id: &str, os: Os) -> Option<&App> {
        self.apps.iter().find(|a| a.id == id && a.os == os)
    }

    /// All the problems in the catalog. Empty = valid.
    pub fn validate(&self) -> Vec<String> {
        let mut err = Vec::new();
        let mut ids = HashSet::new();
        for a in &self.apps {
            if a.id.is_empty() || !ids.insert(format!("app:{}:{:?}", a.id, a.os)) {
                err.push(format!("app {:?}: empty or duplicate id", a.id));
            }
            if a.os == Os::Any || a.paths.is_empty() {
                err.push(format!("app {}: needs one os and at least one path", a.id));
            }
            for p in &a.paths {
                if let Err(e) = parse_pattern(p, true) {
                    err.push(format!("app {}: {e}", a.id));
                } else if p.contains('*') {
                    err.push(format!("app {}: no wildcards in detection paths", a.id));
                }
            }
        }
        for r in &self.rules {
            let mut e = |m: &str| err.push(format!("rule {}: {m}", r.id));
            if r.id.is_empty() || !ids.insert(format!("rule:{}", r.id)) {
                e("empty or duplicate id");
            }
            if r.version == 0 {
                e("version must be 1 or more");
            }
            if r.confidence > 100 {
                e("confidence must be 0..=100");
            }
            if r.locations.is_empty() {
                e("no locations");
            }
            let protected = r.kind == Kind::Protected;
            for l in &r.locations {
                if let Err(m) = parse_pattern(l, protected) {
                    e(&m);
                }
            }
            use SafetyClass::*;
            let ok = match r.kind {
                Kind::Protected => {
                    matches!(r.safety, Protected | Forbidden) && r.method == Method::None
                }
                Kind::Cache | Kind::Temporary => {
                    matches!(r.safety, Safe | Conditional | Review) && r.method != Method::None
                }
                // Spec 2.3: a folder name is not proof. Residual data always needs a person.
                Kind::Residual => r.safety == Review && r.when == When::Uninstalled,
            };
            if !ok {
                e("kind, safety and method do not agree");
            }
            match r.app.as_deref().map(|a| self.app(a, r.os)) {
                Some(None) => e("unknown app for this os"),
                Some(Some(a)) if r.close_app && a.processes.is_empty() => {
                    e("close_app needs app processes")
                }
                None if r.when != When::Any || r.close_app => e("when and close_app need an app"),
                _ => {}
            }
            if r.examples.is_empty() {
                e("needs at least one example");
            }
            if let Some(program) = r.command.first() {
                // A program name only: the tool is found on PATH, never at a catalog path.
                let plain = !program.is_empty() && !program.contains(['/', '\\', ' ', '.']);
                if !plain || r.command.iter().any(|a| a.is_empty()) {
                    e("command must be a program name and arguments that are not empty");
                }
                if !matches!(r.kind, Kind::Cache | Kind::Temporary) {
                    e("only a cache or a temporary rule can have a command");
                }
            }
        }
        err
    }
}

/// Checks the pattern syntax. Returns the start folder (None for an absolute path).
fn parse_pattern(p: &str, system: bool) -> Result<Option<&str>, String> {
    let mut segs = p.split('/');
    let first = segs.next().unwrap_or_default();
    let start = if first.is_empty() {
        // Absolute Linux path: only for protected locations and detection.
        if !system {
            return Err(format!("{p:?}: absolute path in a cleanable rule"));
        }
        None
    } else {
        let name = first
            .strip_prefix('{')
            .and_then(|s| s.strip_suffix('}'))
            .ok_or_else(|| format!("{p:?}: must start with {{folder}} or /"))?;
        let known = USER_DIRS.contains(&name) || (system && SYSTEM_DIRS.contains(&name));
        if !known {
            return Err(format!("{p:?}: folder {{{name}}} not allowed here"));
        }
        Some(name)
    };
    for s in segs {
        let bad = s.is_empty()
            || s == "."
            || s == ".."
            || s.contains(['\\', '{', '}', '?'])
            || (s.contains('*') && s != "*");
        if bad {
            return Err(format!("{p:?}: bad segment {s:?}"));
        }
    }
    Ok(start)
}

/// Known folders of this machine, by name (`home`, `local_app_data`, ...).
#[derive(Debug, Clone)]
pub struct Env {
    pub os: Os,
    pub dirs: HashMap<String, PathBuf>,
}

impl Env {
    fn fold(&self) -> bool {
        self.os == Os::Windows
    }

    /// Path of a pattern without wildcards (detection paths). None if a folder is unknown.
    pub fn resolve(&self, pattern: &str) -> Option<PathBuf> {
        let mut segs = pattern.split('/');
        let first = segs.next()?;
        let mut p = if first.is_empty() {
            PathBuf::from("/")
        } else {
            self.dirs.get(first.trim_matches(['{', '}']))?.clone()
        };
        p.extend(segs);
        Some(p)
    }

    /// Same path for this os: on Windows the verbatim prefix and the case do not count.
    pub fn same(&self, a: &Path, b: &Path) -> bool {
        self.comps(a) == self.comps(b)
    }

    /// Same name of a file or a folder for this os.
    pub fn same_name(&self, a: &str, b: &str) -> bool {
        a == b || self.fold() && a.to_lowercase() == b.to_lowercase()
    }

    /// Locations of the protected rules for this os.
    pub fn protected_paths(&self, cat: &Catalog) -> Vec<PathBuf> {
        cat.rules
            .iter()
            .filter(|r| r.kind == Kind::Protected && r.os.fits(self.os))
            .flat_map(|r| r.locations.iter().filter_map(|l| self.resolve(l)))
            .collect()
    }

    /// Path components as comparable strings. `\\?\C:` and `C:` give the same result.
    pub fn comps(&self, p: &Path) -> Vec<String> {
        let fold = self.fold();
        p.components()
            .filter_map(|c| {
                let s = match c {
                    Component::Prefix(px) => match px.kind() {
                        std::path::Prefix::Disk(d) | std::path::Prefix::VerbatimDisk(d) => {
                            format!("{}:", d as char)
                        }
                        _ => px.as_os_str().to_string_lossy().into_owned(),
                    },
                    Component::RootDir => "/".into(),
                    Component::CurDir => return None,
                    Component::ParentDir => "..".into(),
                    Component::Normal(s) => s.to_string_lossy().into_owned(),
                };
                Some(if fold { s.to_lowercase() } else { s })
            })
            .collect()
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct AppStatus {
    pub id: String,
    pub name: String,
    pub installed: bool,
    pub running: bool,
    /// Detection file that was found.
    pub found: Option<PathBuf>,
    /// Detection files that were checked.
    pub checked: Vec<PathBuf>,
}

/// State of each application of this os. `exists` checks a file; `running` holds lowercase
/// process names.
pub fn detect_apps(
    cat: &Catalog,
    env: &Env,
    exists: impl Fn(&Path) -> bool,
    running: &HashSet<String>,
) -> Vec<AppStatus> {
    cat.apps
        .iter()
        .filter(|a| a.os == env.os)
        .map(|a| {
            let checked: Vec<PathBuf> = a.paths.iter().filter_map(|p| env.resolve(p)).collect();
            let found = checked.iter().find(|p| exists(p)).cloned();
            let is_running = a
                .processes
                .iter()
                .any(|p| running.contains(&p.to_lowercase()));
            AppStatus {
                id: a.id.clone(),
                name: a.name.clone(),
                installed: found.is_some() || is_running,
                running: is_running,
                found,
                checked,
            }
        })
        .collect()
}

enum Seg {
    Lit(String),
    Any,
}

struct Pattern {
    rule: usize,
    location: usize,
    segs: Vec<Seg>,
}

/// Partial matches of the path so far: (pattern index, matched segments).
pub type State = Vec<(u32, u32)>;

pub enum Step {
    /// The node is in the location of this rule. Do not look below it.
    Match {
        rule: usize,
        location: usize,
    },
    Descend(State),
    Stop,
}

/// The active rules of the catalog for one machine and one application state.
pub struct Matcher<'c> {
    pub rules: Vec<&'c Rule>,
    patterns: Vec<Pattern>,
    fold: bool,
    env: Env,
}

impl<'c> Matcher<'c> {
    /// Rules for this os whose `when` agrees with `apps`. Protected rules come first, so they
    /// win over any other rule for the same location.
    pub fn new(cat: &'c Catalog, env: &Env, apps: &[AppStatus]) -> Matcher<'c> {
        let home = env.dirs.get("home").map(|h| env.comps(h));
        let installed = |id: &str| apps.iter().any(|a| a.id == id && a.installed);
        let mut rules: Vec<&Rule> = cat
            .rules
            .iter()
            .filter(|r| r.os.fits(env.os))
            .filter(|r| match (r.when, r.app.as_deref()) {
                (When::Installed, Some(a)) => installed(a),
                (When::Uninstalled, Some(a)) => !installed(a),
                _ => true,
            })
            .collect();
        rules.sort_by_key(|r| r.kind != Kind::Protected);
        let mut patterns = Vec::new();
        for (ri, r) in rules.iter().enumerate() {
            for (li, l) in r.locations.iter().enumerate() {
                let first = l.split('/').next().unwrap_or_default();
                let base = if first.is_empty() {
                    PathBuf::from("/")
                } else if let Some(d) = env.dirs.get(first.trim_matches(['{', '}'])) {
                    d.clone()
                } else {
                    continue; // folder unknown on this machine
                };
                let base = env.comps(&base);
                // Guard: a cleanable rule must stay below the user's home, whatever the
                // environment variables say.
                if r.kind != Kind::Protected && !home.as_ref().is_some_and(|h| base.starts_with(h))
                {
                    continue;
                }
                let mut segs: Vec<Seg> = base.into_iter().map(Seg::Lit).collect();
                for s in l.split('/').skip(1) {
                    segs.push(if s == "*" {
                        Seg::Any
                    } else if env.fold() {
                        Seg::Lit(s.to_lowercase())
                    } else {
                        Seg::Lit(s.to_string())
                    });
                }
                patterns.push(Pattern {
                    rule: ri,
                    location: li,
                    segs,
                });
            }
        }
        Matcher {
            rules,
            patterns,
            fold: env.fold(),
            env: env.clone(),
        }
    }

    pub fn start(&self) -> State {
        (0..self.patterns.len() as u32).map(|i| (i, 0)).collect()
    }

    /// Advances the partial matches by the components of `name` (one for a child, many for
    /// a root path).
    pub fn step(&self, state: &State, name: &str) -> Step {
        let comps = if name.contains(['/', '\\']) || name.ends_with(':') {
            self.env.comps(Path::new(name))
        } else if self.fold {
            vec![name.to_lowercase()]
        } else {
            vec![name.to_string()]
        };
        let mut next = State::new();
        let mut best: Option<usize> = None;
        for &(pi, pos) in state {
            let p = &self.patterns[pi as usize];
            let mut pos = pos as usize;
            let mut alive = true;
            for c in &comps {
                if pos == p.segs.len() {
                    break; // a root inside the location
                }
                match &p.segs[pos] {
                    Seg::Any => pos += 1,
                    Seg::Lit(l) if l == c => pos += 1,
                    _ => {
                        alive = false;
                        break;
                    }
                }
            }
            if !alive {
                continue;
            }
            if pos == p.segs.len() {
                // The state keeps the rule order: the first full match has the priority.
                best = best.or(Some(pi as usize));
            } else {
                next.push((pi, pos as u32));
            }
        }
        match best {
            Some(pi) => Step::Match {
                rule: self.patterns[pi].rule,
                location: self.patterns[pi].location,
            },
            None if next.is_empty() => Step::Stop,
            None => Step::Descend(next),
        }
    }

    /// Rule that matches `path`, for tests and single checks.
    pub fn classify(&self, path: &Path) -> Option<&'c Rule> {
        let mut st = self.start();
        for c in self.env.comps(path) {
            match self.step(&st, &c) {
                Step::Match { rule, .. } => return Some(self.rules[rule]),
                Step::Descend(s) => st = s,
                Step::Stop => return None,
            }
        }
        None
    }
}

#[cfg(test)]
mod tests;
