//! Installed applications with the space that they and their data use.
//!
//! The user can move one data folder to quarantine. It is never a recommendation, and it is
//! never a deletion: the folder holds settings and accounts. Aegis offers only a folder that
//! has one owner (`owned`), and checks it again on disk before the cleanup.
use crate::intelligence::Finding;
use aegis_analyzer::Tree;
use aegis_core::SafetyClass;
use aegis_providers::apps::{common, needed, norm, Program, Programs, Uninstall};
use aegis_rules::{Env, Kind, Method, Risk, Text};
use aegis_scanner::EntryKind;
use aegis_security::DenyReason;
use serde::Serialize;
use std::path::{Path, PathBuf};

pub const RULE: &str = "deep.app-data";
pub const VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize)]
pub struct DataFolder {
    pub node: u32,
    pub path: PathBuf,
    pub allocated: u64,
    /// The user can move it to quarantine.
    pub removable: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct App {
    #[serde(flatten)]
    pub program: Program,
    /// Folder of the program in the last scan.
    pub node: Option<u32>,
    /// Size of the program: from the scan, or else the one that its installer declared.
    pub size: Option<u64>,
    /// `size` comes from the scan.
    pub measured: bool,
    pub can_uninstall: bool,
    /// Other programs can need this one.
    pub needed: bool,
    /// Data folders in AppData that belong to the program, the largest first.
    pub data: Vec<DataFolder>,
}

/// Node of a folder in the tree. None when the scan does not have it.
pub fn find(tree: &Tree, env: &Env, path: &Path) -> Option<u32> {
    let want = env.comps(path);
    tree.roots().iter().find_map(|&root| {
        let have = env.comps(&tree.path(root)?);
        let mut at = root;
        for part in want.strip_prefix(have.as_slice())? {
            at = tree.children(at).find(|(_, n)| env.same_name(n, part))?.0;
        }
        Some(at)
    })
}

/// The program that has the name of the folder. `maker` is the folder above it, when that
/// folder has the name of a publisher.
fn owner(list: &[Program], maker: Option<&str>, name: &str) -> Option<usize> {
    let n = norm(name);
    let full = maker.map(|m| norm(m) + &n);
    list.iter()
        .position(|p| p.ids.iter().any(|i| *i == n || full.as_ref() == Some(i)))
}

/// The program whose name starts with the one of the folder: `IntelliJIdea2024.1` belongs to
/// `IntelliJ IDEA 2024.1.2`. In a folder of a publisher, only its programs count.
fn owner_by_start(list: &[Program], maker: Option<&str>, name: &str) -> Option<usize> {
    let n = norm(name);
    let long = n.chars().count() >= 5 && !common(&n);
    let by_maker = |p: &Program| {
        maker
            .into_iter()
            .all(|m| norm(&p.publisher).starts_with(&norm(m)))
    };
    long.then(|| {
        list.iter()
            .position(|p| norm(&p.name).starts_with(&n) && by_maker(p))
    })?
}

fn publisher(list: &[Program], name: &str) -> bool {
    let n = norm(name);
    n.chars().count() >= 3 && list.iter().any(|p| norm(&p.publisher).starts_with(&n))
}

/// The folders of `AppData` that hold one folder for each program or publisher.
fn bases(env: &Env) -> Vec<PathBuf> {
    let low = env.dirs.get("local_app_data").and_then(|l| l.parent());
    ["local_app_data", "app_data"]
        .iter()
        .filter_map(|b| env.dirs.get(*b).cloned())
        .chain(low.map(|l| l.join("LocalLow")))
        .collect()
}

fn is_exe(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".exe")
}

/// The program that owns the data folder `path`, when the folder can go without damage to
/// another program. `None` for a folder of Windows, of a publisher or with a program in it.
fn owned<'a>(env: &Env, list: &'a [Program], path: &Path) -> Option<&'a Program> {
    let name = path.file_name()?.to_str()?;
    let up = path.parent()?;
    let bases = bases(env);
    let is_base = |p: &Path| bases.iter().any(|b| env.same(b, p));
    let app = if is_base(up) {
        let n = norm(name);
        if n == "microsoft" || crate::leftover::shared(&n) {
            return None;
        }
        owner(list, None, name).or_else(|| {
            // `Intel` can be of many programs, but `Code` is only of one.
            owner_by_start(list, None, name).filter(|_| !publisher(list, name))
        })
    } else {
        // Windows removes the data of a store program when it uninstalls the program.
        let maker = up.file_name()?.to_str()?;
        if !is_base(up.parent()?) || maker.eq_ignore_ascii_case("Packages") {
            return None;
        }
        owner(list, Some(maker), name).or_else(|| owner_by_start(list, Some(maker), name))
    }?;
    let target = env.comps(path);
    let inside = |p: &Path| env.comps(p).starts_with(&target);
    let holds_program = list.iter().any(|p| {
        let exe = match &p.uninstall {
            Some(Uninstall::Run { exe, .. }) => Some(exe),
            _ => None,
        };
        p.path.iter().chain(exe).any(|p| inside(p))
    });
    (!holds_program).then(|| &list[app])
}

/// The items for a cleanup plan that moves the data folders `nodes` to quarantine. A folder
/// that the user cannot remove is not in the result.
pub fn findings(tree: &Tree, env: &Env, programs: &Programs, nodes: &[u32]) -> Vec<Finding> {
    let mut out = Vec::new();
    for a in overview(Some(tree), env, programs) {
        let app = &a.program.name;
        for d in a.data.iter().filter(|d| d.removable) {
            if !nodes.contains(&d.node) {
                continue;
            }
            out.push(Finding {
                node: d.node,
                path: d.path.clone(),
                rule: RULE.into(),
                rule_version: VERSION,
                provider: "deep".into(),
                kind: Kind::Residual,
                safety: SafetyClass::Review,
                risk: Risk::Medium,
                method: Method::Quarantine,
                confidence: 60,
                app: None,
                name: Text {
                    en: format!("Data of {app}"),
                    es: format!("Datos de {app}"),
                },
                reason: Text {
                    en: "You selected this folder in Applications.".into(),
                    es: "Seleccionaste esta carpeta en Aplicaciones.".into(),
                },
                allocated: d.allocated,
                files: tree.brief(d.node).map_or(0, |b| b.2),
                reclaimable: d.allocated,
                recommended: false,
                project: None,
                evidence: Vec::new(),
            });
        }
    }
    out
}

/// Checks on disk that `target` is still the data of one program, and that it is closed.
pub fn check(
    env: &Env,
    programs: &Programs,
    running: &std::collections::HashSet<String>,
    target: &Path,
    version: u32,
) -> Result<(), DenyReason> {
    use DenyReason::*;
    let app = owned(env, &programs.list, target)
        .filter(|_| version == VERSION)
        .ok_or(RuleChanged)?;
    for e in std::fs::read_dir(target).map_err(|_| Missing)? {
        let e = e.map_err(|_| NotCleanable)?;
        if is_exe(&e.file_name().to_string_lossy()) {
            return Err(NotCleanable);
        }
    }
    let open = running
        .iter()
        .map(|p| norm(p.trim_end_matches(".exe")))
        .any(|p| app.ids.contains(&p));
    if open {
        return Err(AppRunning);
    }
    Ok(())
}

/// The programs with their sizes. Without a scan, there are no data folders.
pub fn overview(tree: Option<&Tree>, env: &Env, programs: &Programs) -> Vec<App> {
    let list = &programs.list;
    let mut out: Vec<App> = list
        .iter()
        .map(|p| {
            let node = tree
                .zip(p.path.as_ref())
                .and_then(|(t, path)| find(t, env, path));
            let measured = tree.zip(node).and_then(|(t, n)| t.brief(n)).map(|b| b.1);
            App {
                program: p.clone(),
                node,
                // A folder that Aegis cannot read has a size of 0 in the scan.
                size: measured.filter(|s| *s > 0).or(p.declared),
                measured: measured.is_some_and(|s| s > 0),
                can_uninstall: p.uninstall.is_some(),
                needed: needed(&p.name),
                data: Vec::new(),
            }
        })
        .collect();
    let Some(tree) = tree else {
        out.retain(|a| !a.program.gone);
        return out;
    };
    let dirs = |id: u32| {
        tree.children(id)
            .filter(|(k, _)| tree.brief(*k).is_some_and(|b| b.0 == EntryKind::Dir))
    };
    let mut add = |app: usize, node: u32| {
        let (Some(path), Some(b)) = (tree.path(node), tree.brief(node)) else {
            return;
        };
        // A program that lives in AppData already counts as the program.
        let holds_program = list[app]
            .path
            .as_ref()
            .is_some_and(|p| env.comps(p).starts_with(&env.comps(&path)));
        // The uninstaller can remove data that the scan still shows.
        let missing = list[app].gone && !path.exists();
        if b.1 > 0 && !holds_program && !missing {
            let removable = owned(env, list, &path).is_some()
                && !tree.children(node).any(|(_, name)| is_exe(name));
            out[app].data.push(DataFolder {
                node,
                removable,
                path,
                allocated: b.1,
            });
        }
    };
    for base in bases(env).iter().filter_map(|b| find(tree, env, b)) {
        for (id, name) in dirs(base) {
            // `Programs` holds programs, not data. `Packages` holds the data of the store.
            if name.eq_ignore_ascii_case("Programs") {
                continue;
            }
            if let Some(app) = owner(list, None, name) {
                add(app, id);
                continue;
            }
            let mut found = false;
            if name.eq_ignore_ascii_case("Packages") || publisher(list, name) {
                for (k, child) in dirs(id) {
                    let app = owner(list, Some(name), child);
                    if let Some(app) = app.or_else(|| owner_by_start(list, Some(name), child)) {
                        add(app, k);
                        found = true;
                    }
                }
            }
            if let Some(app) = owner_by_start(list, None, name).filter(|_| !found) {
                add(app, id);
            }
        }
    }
    for a in &mut out {
        a.data.sort_by_key(|d| std::cmp::Reverse(d.allocated));
    }
    // Nothing of it is here any more.
    out.retain(|a| !a.program.gone || !a.data.is_empty());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use aegis_analyzer::TreeBuilder;
    use aegis_rules::Os;
    use aegis_scanner::Entry;

    #[test]
    fn finds_the_data_of_each_program() {
        let base = PathBuf::from(if cfg!(windows) { r"C:\u" } else { "/u" });
        let local = base.join("AppData").join("Local");
        let mut b = TreeBuilder::default();
        let mut paths: Vec<PathBuf> = Vec::new();
        for (path, size) in [
            ("", 0),
            ("AppData", 0),
            ("AppData/Local", 0),
            ("AppData/Local/Notes", 0),
            ("AppData/Local/Notes/a", 100),
            ("AppData/Local/Maker", 0),
            ("AppData/Local/Maker/Paint", 0),
            ("AppData/Local/Maker/Paint/b", 40),
            ("AppData/Local/Maker/Other", 0),
            ("AppData/Local/Maker/Other/c", 7),
            ("AppData/Local/Maker/Tool", 0),
            ("AppData/Local/Maker/Tool/run.EXE", 3),
            ("AppData/Local/chat", 0),
            ("AppData/Local/chat/chat.bin", 5),
            ("bin", 0),
            ("bin/notes.bin", 30),
        ] {
            let path = path
                .split('/')
                .filter(|s| !s.is_empty())
                .fold(base.clone(), |p, s| p.join(s));
            let parent = paths
                .iter()
                .position(|p| Some(p.as_path()) == path.parent());
            b.push(&Entry {
                id: paths.len() as u32,
                parent: parent.map(|p| p as u32),
                path: path.clone(),
                kind: if size > 0 {
                    EntryKind::File
                } else {
                    EntryKind::Dir
                },
                depth: 0,
                logical_size: size,
                allocated_size: size,
                identity: None,
                shared: false,
                modified: 1,
            });
            paths.push(path);
        }
        let tree = b.finish();
        let env = Env {
            os: Os::current(),
            dirs: [("local_app_data".to_string(), local.clone())].into(),
        };
        let mut p = Programs::default();
        for (name, publisher, path) in [
            ("Notes 3.1", "Someone", Some(base.join("bin"))),
            ("Maker Paint (x64)", "Maker Inc.", None),
            ("Maker Tool", "Maker Inc.", None),
            ("Chat", "", Some(local.join("chat"))),
        ] {
            p.push(Program {
                name: name.into(),
                publisher: publisher.into(),
                path,
                declared: Some(9),
                ..Default::default()
            });
        }
        let got: Vec<_> = overview(Some(&tree), &env, &p)
            .into_iter()
            .map(|a| {
                (
                    a.size,
                    a.measured,
                    a.data
                        .iter()
                        .map(|d| (d.allocated, d.removable))
                        .collect::<Vec<_>>(),
                )
            })
            .collect();
        assert_eq!(
            got,
            [
                (Some(30), true, vec![(100, true)]),
                (Some(9), false, vec![(40, true)]),
                // The folder holds a program: Aegis does not offer to remove it.
                (Some(9), false, vec![(3, false)]),
                // The program itself is in this folder: it does not count twice.
                (Some(5), true, vec![]),
            ]
        );
        assert!(overview(None, &env, &p)
            .iter()
            .all(|a| a.data.is_empty() && !a.measured));
    }
}
