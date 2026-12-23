//! Data that removed programs left in `AppData/Local` and `AppData/Roaming`.
//!
//! A folder name proves nothing alone, so all these facts are necessary:
//!
//! - No program on this computer can own the name (`Programs::knows`).
//! - Nobody changed a file in the folder for `IDLE_DAYS`.
//! - The folder has no program file: a program without an installer can live there.
//! - It has no personal data that Aegis knows: saved games, wallets, keys, documents.
//!
//! The result is always for review. It can go only to quarantine, never to a deletion. A
//! cleanup checks the same facts again on disk.
use crate::{
    apps::find,
    intelligence::{Evidence, Finding},
};
use aegis_analyzer::Tree;
use aegis_core::SafetyClass;
use aegis_providers::apps::{norm, Programs};
use aegis_rules::{Env, Kind, Method, Risk, Text};
use aegis_scanner::EntryKind;
use aegis_security::DenyReason;
use std::{collections::HashSet, path::Path};

pub const RULE: &str = "deep.leftover";
pub const VERSION: u32 = 1;
pub const IDLE_DAYS: u32 = 90;
const MIN_BYTES: u64 = 1 << 20;
const DAY: u64 = 86_400;
/// The folders that hold one folder for each program.
const BASES: [&str; 2] = ["local_app_data", "app_data"];

/// Folders of Windows, of drivers and of Aegis, and folders that many programs share.
const KEEP: &[&str] = &[
    "aegis",
    "amd",
    "appaegisdesktop",
    "applicationdata",
    "ati",
    "backup",
    "cache",
    "comms",
    "connecteddevicesplatform",
    "crashdumps",
    "crashreportclient",
    "d3dscache",
    "dbg",
    "diagnostics",
    "elevateddiagnostics",
    "fontconfig",
    "history",
    "identities",
    "inethistory",
    "intel",
    "isolatedstorage",
    "macromedia",
    "nvidia",
    "nvidiacorporation",
    "packagecache",
    "packagemanagement",
    "packages",
    "peerdistrepub",
    "placeholdertilelogofolder",
    "plugins",
    "programs",
    "publishers",
    "realtek",
    "speech",
    "temp",
    "toastnotificationmanagercompat",
    "virtualstore",
];

/// Data that only the user can make again: a part of a name, folders and extensions. A part
/// also finds `mf_save.hg` and `autosave`.
const PERSONAL_PARTS: &[&str] = &["save", "wallet"];
const PERSONAL_DIRS: &[&str] = &["backup", "backups", "keys", "keystore"];
const PERSONAL_EXTS: &[&str] = &[
    "anki2", "anki21", "doc", "docx", "gpg", "jks", "kdbx", "key", "odt", "ost", "p12", "pem",
    "pfx", "ppk", "ppt", "pptx", "psd", "pst", "sav", "save", "wallet", "xls", "xlsx",
];
const PROGRAM_EXTS: &[&str] = &["exe", "msi"];

/// True for the normalized name of a folder that many programs or Windows use.
pub fn shared(n: &str) -> bool {
    has(KEEP, n)
}

fn has(list: &[&str], n: &str) -> bool {
    list.binary_search(&n).is_ok()
}

/// The name can be the one of a removed program.
fn candidate(name: &str, programs: &Programs) -> bool {
    let n = norm(name);
    // `{...}` is an identifier, and `Microsoft...` is Windows, Office or a tool of them.
    let known = name.starts_with(['{', '.']) || n.starts_with("microsoft") || has(KEEP, &n);
    !known && !programs.knows(name)
}

/// False when the entry shows that the folder must stay.
fn harmless(name: &str, dir: bool) -> bool {
    let n = norm(name);
    if PERSONAL_PARTS.iter().any(|p| n.contains(p)) {
        return false;
    }
    if dir {
        return !has(PERSONAL_DIRS, &n);
    }
    let ext = name
        .rsplit_once('.')
        .map_or(String::new(), |(_, e)| e.to_lowercase());
    !has(PERSONAL_EXTS, &ext) && !has(PROGRAM_EXTS, &ext)
}

fn idle_days(now: u64, newest: u64) -> Option<u32> {
    let days = now.saturating_sub(newest) / DAY;
    (newest > 0 && days >= u64::from(IDLE_DAYS)).then_some(days as u32)
}

/// Days without a change, or None when the folder must stay.
fn idle_in_tree(tree: &Tree, id: u32, programs: &Programs, now: u64) -> Option<u32> {
    // The folder can have the name of the maker, and its folders the names of the programs.
    if tree
        .children(id)
        .any(|(k, n)| is_dir(tree, k) && norm(n).len() >= 4 && programs.exact(n))
    {
        return None;
    }
    let mut newest = tree.modified(id);
    let mut open = vec![id];
    while let Some(d) = open.pop() {
        for (k, name) in tree.children(d) {
            let at = tree.modified(k);
            // An entry without a time counts as a recent change.
            if at == 0 || !harmless(name, is_dir(tree, k)) {
                return None;
            }
            newest = newest.max(at);
            if is_dir(tree, k) {
                open.push(k);
            }
        }
        idle_days(now, newest.into())?;
    }
    idle_days(now, newest.into())
}

fn is_dir(tree: &Tree, id: u32) -> bool {
    tree.brief(id).is_some_and(|b| b.0 == EntryKind::Dir)
}

/// Folders of removed programs in the tree. `skip` holds the folders that contain a finding
/// of the catalog: no byte counts twice.
pub fn detect(
    tree: &Tree,
    env: &Env,
    programs: &Programs,
    skip: &HashSet<u32>,
    now: u64,
) -> Vec<Finding> {
    let mut out = Vec::new();
    for base in BASES.iter().filter_map(|b| env.dirs.get(*b)) {
        let Some(base) = find(tree, env, base) else {
            continue;
        };
        for (id, name) in tree.children(base) {
            let Some((EntryKind::Dir, allocated, files)) = tree.brief(id) else {
                continue;
            };
            if allocated < MIN_BYTES || skip.contains(&id) || !candidate(name, programs) {
                continue;
            }
            let (Some(days), Some(path)) = (idle_in_tree(tree, id, programs, now), tree.path(id))
            else {
                continue;
            };
            out.push(Finding {
                node: id,
                path,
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
                    en: format!("{name}: possible data of a removed program"),
                    es: format!("{name}: posibles datos de un programa quitado"),
                },
                reason: Text {
                    en: "No program on this computer has this name, and nobody changed these files for a long time. It can hold settings of a program that you want to install again. Aegis moves it to quarantine, and you can restore it.".into(),
                    es: "Ningún programa de este equipo tiene este nombre y nadie cambió estos archivos desde hace mucho tiempo. Puede tener ajustes de un programa que quieras instalar de nuevo. Aegis lo mueve a cuarentena y puedes restaurarlo.".into(),
                },
                allocated,
                files,
                reclaimable: allocated,
                recommended: false,
                project: None,
                evidence: vec![
                    Evidence::NoProgram {
                        folder: name.to_string(),
                        programs: programs.list.len(),
                    },
                    Evidence::Idle { days },
                ],
            });
        }
    }
    out
}

/// Checks on disk that `target` is still the data of a removed program.
pub fn check(
    env: &Env,
    programs: &Programs,
    target: &Path,
    version: u32,
    now: u64,
) -> Result<(), DenyReason> {
    use DenyReason::*;
    if version != VERSION {
        return Err(RuleChanged);
    }
    let name = target.file_name().and_then(|n| n.to_str()).ok_or(Unknown)?;
    let parent = target.parent().ok_or(Unknown)?;
    if !BASES
        .iter()
        .filter_map(|b| env.dirs.get(*b))
        .any(|b| env.same(b, parent))
        || !candidate(name, programs)
    {
        return Err(RuleChanged);
    }
    let seconds = |md: &std::fs::Metadata| {
        let t = md.modified().ok()?;
        Some(t.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs())
    };
    let md = std::fs::symlink_metadata(target).map_err(|_| Missing)?;
    if !md.is_dir() {
        return Err(RuleChanged);
    }
    let mut newest = seconds(&md).ok_or(NotCleanable)?;
    let mut open = vec![target.to_path_buf()];
    let mut top = true;
    while let Some(d) = open.pop() {
        // What Aegis cannot read, it cannot check.
        for e in std::fs::read_dir(&d).map_err(|_| NotCleanable)? {
            let e = e.map_err(|_| NotCleanable)?;
            let md = e.metadata().map_err(|_| NotCleanable)?;
            let name = e.file_name();
            let name = name.to_string_lossy();
            let dir = md.is_dir();
            if !harmless(&name, dir)
                || top && dir && norm(&name).len() >= 4 && programs.exact(&name)
            {
                return Err(NotCleanable);
            }
            newest = newest.max(seconds(&md).filter(|s| *s > 0).ok_or(NotCleanable)?);
            if dir && !aegis_platform::is_link_like(&md) {
                open.push(e.path());
            }
        }
        top = false;
    }
    idle_days(now, newest).map(|_| ()).ok_or(NotCleanable)
}

#[cfg(test)]
mod tests;
