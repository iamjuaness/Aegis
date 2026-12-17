//! Duplicate files: files of the last scan with the same contents. Read only: Aegis shows the
//! copies and never removes one, because a copy of user data is not a cache and no rule can
//! say which copy is safe to remove.
use aegis_analyzer::Tree;
use aegis_platform::{NativePlatform, Platform};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    fs::File,
    io::{self, Read},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

/// Bytes that the first pass reads from each file.
const HEAD: u64 = 64 * 1024;
/// Groups sent to the UI. The totals count all the groups.
const MAX_GROUPS: usize = 300;

#[derive(Debug, Clone, Serialize)]
pub struct Group {
    /// Logical size of one copy.
    pub size: u64,
    pub paths: Vec<PathBuf>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Duplicates {
    /// Biggest waste first.
    pub groups: Vec<Group>,
    /// All the groups, also the ones that are not in `groups`.
    pub total_groups: u64,
    /// Bytes that the extra copies use: size × (copies − 1).
    pub wasted: u64,
    /// Files that were read.
    pub read: u64,
    /// Files that could not be read.
    pub errors: u64,
    pub cancelled: bool,
}

fn hash(path: &Path, limit: Option<u64>, stop: &AtomicBool) -> io::Result<[u8; 32]> {
    let f = File::open(path)?;
    let mut r: Box<dyn Read> = match limit {
        Some(n) => Box::new(f.take(n)),
        None => Box::new(f),
    };
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        // A big file takes minutes: stop inside the file too.
        if stop.load(Ordering::Relaxed) {
            return Err(io::ErrorKind::Interrupted.into());
        }
        let n = r.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().into())
}

/// Splits `files` by the hash of `limit` bytes (None = all). Keeps groups of 2 or more.
fn split(
    files: Vec<PathBuf>,
    limit: Option<u64>,
    out: &mut Duplicates,
    stop: &AtomicBool,
) -> Vec<Vec<PathBuf>> {
    let mut by: HashMap<[u8; 32], Vec<PathBuf>> = HashMap::new();
    for p in files {
        if stop.load(Ordering::Relaxed) {
            out.cancelled = true;
            break;
        }
        match hash(&p, limit, stop) {
            Ok(h) => by.entry(h).or_default().push(p),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => out.cancelled = true,
            Err(_) => out.errors += 1,
        }
    }
    by.into_values().filter(|g| g.len() > 1).collect()
}

/// Finds the files of `tree` with `min` bytes or more that have the same contents. `stop`
/// cancels the search; the result then holds what was found until that moment.
pub fn find(tree: &Tree, min: u64, stop: &AtomicBool) -> Duplicates {
    let min = min.max(1);
    let mut out = Duplicates::default();
    let mut by_size: HashMap<u64, Vec<u32>> = HashMap::new();
    for (id, size) in tree.files_at_least(min) {
        by_size.entry(size).or_default().push(id);
    }
    let mut sizes: Vec<(u64, Vec<u32>)> =
        by_size.into_iter().filter(|(_, v)| v.len() > 1).collect();
    // Big files first: if the user cancels, the result already has the biggest waste.
    sizes.sort_by_key(|s| std::cmp::Reverse(s.0));
    let mut groups = Vec::new();
    for (size, ids) in sizes {
        if out.cancelled || stop.load(Ordering::Relaxed) {
            out.cancelled = true;
            break;
        }
        // Hard links are one file with two names: keep one name for each file identity.
        // On Windows the scanner does not mark hard links, so this check is necessary.
        let mut seen = HashSet::new();
        let paths: Vec<PathBuf> = ids
            .into_iter()
            .filter_map(|id| tree.path(id))
            .filter(|p| match NativePlatform.file_identity(p) {
                Ok(i) => seen.insert(i),
                Err(_) => false,
            })
            .collect();
        if paths.len() < 2 {
            continue;
        }
        out.read += paths.len() as u64;
        for g in split(paths, Some(HEAD), &mut out, stop) {
            let full = if size <= HEAD {
                vec![g]
            } else {
                split(g, None, &mut out, stop)
            };
            groups.extend(full.into_iter().map(|paths| Group { size, paths }));
        }
    }
    out.total_groups = groups.len() as u64;
    out.wasted = groups
        .iter()
        .map(|g| g.size * (g.paths.len() as u64 - 1))
        .sum();
    groups.sort_by_key(|g| std::cmp::Reverse(g.size * (g.paths.len() as u64 - 1)));
    groups.truncate(MAX_GROUPS);
    for g in &mut groups {
        g.paths.sort();
    }
    out.groups = groups;
    out
}
