//! Intelligence engine (Stage 3). It walks the analyzer tree with the active rules and makes
//! explainable recommendations. It only reads: it never changes a file.
use aegis_analyzer::Tree;
use aegis_core::SafetyClass;
use aegis_rules::{
    detect_apps, AppStatus, Catalog, Env, Kind, Matcher, Method, Os, Risk, Step, Text,
};
use serde::Serialize;
use std::{path::PathBuf, sync::OnceLock};

/// A cleanable finding smaller than this is not recommended: the gain does not justify an
/// operation (spec 2.2).
pub const MIN_USEFUL_BYTES: u64 = 50 << 20;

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
    /// Safe or conditional, and large enough to be worth it.
    pub recommended: bool,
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
    analyze(tree, cat, &env, apps)
}

/// Same inputs give the same report.
pub fn analyze(tree: &Tree, cat: &Catalog, env: &Env, apps: Vec<AppStatus>) -> Report {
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
            let cleanable = matches!(safety, SafetyClass::Safe | SafetyClass::Conditional);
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
                recommended: cleanable && reclaimable >= MIN_USEFUL_BYTES,
                evidence,
            })
        })
        .collect();
    // Deep findings (projects, downloads, old files). A path that a catalog rule already
    // covers, or that holds one, is left out: no byte counts twice.
    let covered: Vec<Vec<u32>> = findings
        .iter()
        .filter_map(|f| tree.ancestors(f.node))
        .map(|a| a.into_iter().map(|(id, _)| id).collect())
        .collect();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    for d in crate::deep::detect(tree, env, now) {
        let below = tree.ancestors(d.node).is_some_and(|a| {
            findings
                .iter()
                .any(|f| a.iter().any(|(id, _)| *id == f.node))
        });
        let above = covered.iter().any(|c| c.contains(&d.node));
        if !below && !above {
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
            SafetyClass::Safe | SafetyClass::Conditional => {
                totals.cleanable += f.reclaimable;
                if f.recommended {
                    totals.recommended += f.reclaimable;
                }
            }
            SafetyClass::Review => totals.review += f.reclaimable,
            SafetyClass::Protected | SafetyClass::Forbidden => totals.protected += f.allocated,
        }
    }
    Report {
        catalog_version: cat.version,
        apps,
        findings,
        totals,
    }
}

#[cfg(test)]
mod tests;
