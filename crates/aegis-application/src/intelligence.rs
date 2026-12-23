//! Intelligence engine (Stage 3). It walks the analyzer tree with the active rules and makes
//! explainable recommendations. It only reads: it never changes a file.
use aegis_analyzer::Tree;
use aegis_core::SafetyClass;
use aegis_providers::apps::Programs;
use aegis_rules::{
    detect_apps, AppStatus, Catalog, Env, Kind, Matcher, Method, Os, Risk, Step, Text,
};
use serde::Serialize;
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Mutex, OnceLock,
    },
};

/// A cleanable finding smaller than this is not recommended: the gain does not justify an
/// operation (spec 2.2).
pub const MIN_USEFUL_BYTES: u64 = 50 << 20;

/// How much Aegis selects for the user. A profile changes only the selection. The safety
/// class, the checks and the method of an item stay the same, and no profile selects an item
/// to review.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Profile {
    /// Only what a program makes again by itself.
    Careful,
    /// Also what is safe under a condition, for example the build folder of a project.
    #[default]
    Balanced,
    /// Also the small items.
    Advanced,
}

impl Profile {
    /// The saved profile. A text that this version does not know gives the careful one.
    pub fn parse(saved: Option<&str>) -> Self {
        match saved {
            None | Some("balanced") => Profile::Balanced,
            Some("advanced") => Profile::Advanced,
            Some(_) => Profile::Careful,
        }
    }

    fn selects(self, f: &Finding) -> bool {
        let useful = f.reclaimable >= MIN_USEFUL_BYTES;
        match (self, f.safety) {
            (Profile::Careful, SafetyClass::Safe) => useful && f.risk == Risk::Low,
            (Profile::Balanced, SafetyClass::Safe | SafetyClass::Conditional) => useful,
            (Profile::Advanced, SafetyClass::Safe | SafetyClass::Conditional) => f.reclaimable > 0,
            _ => false,
        }
    }
}

/// A fact that supports a finding. The UI shows them as the explanation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Evidence {
    /// The path is in a location that the rule names.
    Location {
        pattern: String,
    },
    /// `path` is None when only a running process proves the installation.
    AppInstalled {
        app: String,
        path: Option<PathBuf>,
    },
    /// No detection file found and no process running.
    AppNotFound {
        app: String,
        checked: Vec<PathBuf>,
    },
    AppRunning {
        app: String,
    },
    /// Bytes of files with other hard links. A cleanup does not free them.
    HardLinks {
        bytes: u64,
    },
    /// Days since anyone changed the item.
    Idle {
        days: u32,
    },
    /// No program on this computer can own this folder name.
    NoProgram {
        folder: String,
        /// Installed programs that Aegis compared.
        programs: usize,
    },
    /// The folder belongs to a project. `marker` is the file that shows it ("" if none).
    Project {
        marker: String,
    },
}

#[derive(Debug, Clone, Serialize)]
pub struct Finding {
    pub node: u32,
    pub path: PathBuf,
    pub rule: String,
    pub rule_version: u32,
    pub provider: String,
    pub kind: Kind,
    pub safety: SafetyClass,
    pub risk: Risk,
    pub method: Method,
    pub confidence: u8,
    pub app: Option<String>,
    pub name: Text,
    pub reason: Text,
    pub allocated: u64,
    pub files: u32,
    /// Space that a cleanup can free. 0 for protected locations.
    pub reclaimable: u64,
    /// The profile selects it. The first value is the one of the balanced profile.
    pub recommended: bool,
    /// Main folder of the project that owns this build or dependency folder.
    pub project: Option<PathBuf>,
    pub evidence: Vec<Evidence>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Totals {
    pub recommended: u64,
    /// Safe and conditional findings, of any size.
    pub cleanable: u64,
    pub review: u64,
    pub protected: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub catalog_version: u32,
    pub apps: Vec<AppStatus>,
    pub findings: Vec<Finding>,
    pub totals: Totals,
    pub profile: Profile,
}

impl Report {
    /// Selects the findings of `profile` as recommended.
    pub fn select(&mut self, profile: Profile) {
        self.profile = profile;
        self.totals.recommended = 0;
        for f in &mut self.findings {
            f.recommended = profile.selects(f);
            if f.recommended {
                self.totals.recommended += f.reclaimable;
            }
        }
    }
}

fn rank(s: SafetyClass) -> u8 {
    use SafetyClass::*;
    match s {
        Safe => 0,
        Conditional => 1,
        Review => 2,
        Protected => 3,
        Forbidden => 4,
    }
}

/// The built-in catalog. Tests make sure that it is valid.
pub fn catalog() -> &'static Catalog {
    static C: OnceLock<Catalog> = OnceLock::new();
    C.get_or_init(|| Catalog::builtin().expect("built-in rule catalog is not valid"))
}

pub fn native_env() -> Env {
    Env {
        os: Os::current(),
        dirs: aegis_platform::known_folders()
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect(),
    }
}

/// Recommendations for the tree with the application state of now. Call it again after an
/// application is installed, removed, started or closed.
pub fn run(tree: &Tree) -> Report {
    let cat = catalog();
    let env = native_env();
    let apps = detect_apps(
        cat,
        &env,
        |p| std::fs::symlink_metadata(p).is_ok(),
        &aegis_platform::running_processes(),
    );
    analyze(tree, cat, &env, apps, &Programs::native())
}

/// Finds the space that a cleanup really frees. The space of a file is free only when all its
/// names (hard links) are gone. pnpm, uv and cargo use many hard links.
///
/// Call it after a scan. It opens each file of the findings, but it does not read them.
/// `report` must come from `tree`.
pub fn check_links(tree: &mut Tree, report: &Report, cancel: &AtomicBool) {
    for f in &report.findings {
        if f.allocated < MIN_USEFUL_BYTES || f.kind == Kind::Protected {
            continue;
        }
        check_node(tree, f.node, cancel);
    }
}

fn check_node(tree: &mut Tree, node: u32, cancel: &AtomicBool) {
    {
        let Some(files) = tree.unchecked_files(node) else {
            return;
        };
        let next = AtomicUsize::new(0);
        // File id -> (names of the file, names in this finding, size on disk).
        let seen = Mutex::new(HashMap::<u64, (u32, u32, u64)>::new());
        let workers = std::thread::available_parallelism().map_or(4, |n| n.get().min(8));
        std::thread::scope(|s| {
            for _ in 0..workers.min(files.len()) {
                s.spawn(|| {
                    while let Some((p, size)) = files.get(next.fetch_add(1, Ordering::Relaxed)) {
                        if cancel.load(Ordering::Relaxed) {
                            return;
                        }
                        // A file that does not open counts as free: the cleanup reports it.
                        if let Ok((id, links @ 2..)) = aegis_platform::link_count(p) {
                            seen.lock()
                                .unwrap()
                                .entry(id)
                                .or_insert((links, 0, *size))
                                .1 += 1;
                        }
                    }
                });
            }
        });
        if cancel.load(Ordering::Relaxed) {
            return;
        }
        let stays = seen
            .into_inner()
            .unwrap()
            .into_values()
            .map(|(links, here, size)| {
                let gone = u64::from(here >= links);
                size * (u64::from(here) - gone)
            })
            .sum();
        tree.set_checked(node, stays);
    }
}

/// Same inputs give the same report.
pub fn analyze(
    tree: &Tree,
    cat: &Catalog,
    env: &Env,
    apps: Vec<AppStatus>,
    programs: &Programs,
) -> Report {
    let m = Matcher::new(cat, env, &apps);
    let mut hits = Vec::new();
    // The walk stops at the first match, so findings never overlap: no byte counts twice.
    tree.walk(&m.start(), |id, name, st| match m.step(st, name) {
        Step::Match { rule, location } => {
            hits.push((id, rule, location));
            None
        }
        Step::Descend(s) => Some(s),
        Step::Stop => None,
    });
    let mut findings: Vec<Finding> = hits
        .into_iter()
        .filter_map(|(id, ri, li)| {
            let r = m.rules[ri];
            let row = tree.node(id)?;
            // An empty cache or temporary folder gives no information to the user.
            if r.kind != Kind::Protected && row.allocated == 0 {
                return None;
            }
            let mut evidence = vec![Evidence::Location {
                pattern: r.locations[li].clone(),
            }];
            let mut safety = r.safety;
            if let Some(a) = r
                .app
                .as_deref()
                .and_then(|a| apps.iter().find(|s| s.id == a))
            {
                evidence.push(if a.installed {
                    Evidence::AppInstalled {
                        app: a.name.clone(),
                        path: a.found.clone(),
                    }
                } else {
                    Evidence::AppNotFound {
                        app: a.name.clone(),
                        checked: a.checked.clone(),
                    }
                });
                if a.running {
                    evidence.push(Evidence::AppRunning {
                        app: a.name.clone(),
                    });
                    if r.close_app && safety == SafetyClass::Safe {
                        safety = SafetyClass::Conditional;
                    }
                }
            }
            let protected = r.kind == Kind::Protected;
            let shared = if protected {
                0
            } else {
                tree.shared_allocated(id)
            };
            if shared > 0 {
                evidence.push(Evidence::HardLinks { bytes: shared });
            }
            let reclaimable = if protected { 0 } else { row.allocated - shared };
            Some(Finding {
                node: id,
                path: tree.path(id)?,
                rule: r.id.clone(),
                rule_version: r.version,
                provider: r.provider.clone(),
                kind: r.kind,
                safety,
                risk: r.risk,
                method: r.method,
                confidence: r.confidence,
                app: r.app.clone(),
                name: r.name.clone(),
                reason: r.reason.clone(),
                allocated: row.allocated,
                files: row.files,
                reclaimable,
                recommended: false,
                project: None,
                evidence,
            })
        })
        .collect();
    // Deep findings (projects, downloads, old files). A path that a catalog rule already
    // covers, or that holds one, is left out: no byte counts twice.
    let covered: HashSet<u32> = findings
        .iter()
        .filter_map(|f| tree.ancestors(f.node))
        .flatten()
        .map(|(id, _)| id)
        .collect();
    let now = crate::now();
    let gone = crate::leftover::detect(tree, env, programs, &covered, now);
    let whole = gone.iter().map(|f| f.node).collect();
    for mut d in gone
        .into_iter()
        .chain(crate::deep::detect(tree, env, &whole, now))
    {
        let below = tree.ancestors(d.node).is_some_and(|a| {
            findings
                .iter()
                .any(|f| a.iter().any(|(id, _)| *id == f.node))
        });
        let above = covered.contains(&d.node);
        if !below && !above {
            let shared = tree.shared_allocated(d.node);
            if shared > 0 {
                d.evidence.push(Evidence::HardLinks { bytes: shared });
                d.reclaimable = d.allocated - shared;
            }
            findings.push(d);
        }
    }
    findings.sort_by(|a, b| {
        rank(a.safety)
            .cmp(&rank(b.safety))
            .then(b.reclaimable.cmp(&a.reclaimable))
            .then(b.allocated.cmp(&a.allocated))
            .then(a.path.cmp(&b.path))
    });
    let mut totals = Totals::default();
    for f in &findings {
        match f.safety {
            SafetyClass::Safe | SafetyClass::Conditional => totals.cleanable += f.reclaimable,
            SafetyClass::Review => totals.review += f.reclaimable,
            SafetyClass::Protected | SafetyClass::Forbidden => totals.protected += f.allocated,
        }
    }
    let mut report = Report {
        catalog_version: cat.version,
        apps,
        findings,
        totals,
        profile: Profile::default(),
    };
    report.select(Profile::default());
    report
}

#[cfg(test)]
mod tests;
