//! Incremental scan: puts the changes of the disk in a tree that is already in memory.
//!
//! The journal of the volume tells which folders changed. Only those folders are read again,
//! so the cost depends on the changes and not on the size of the disk.
use super::*;
use aegis_scanner::{list, walk, Changed, Metrics, ScanError, ScanOptions, ScanSummary, Start};
use std::{
    path::Path,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed},
        Mutex,
    },
};

type Listing = std::io::Result<(Vec<Entry>, Vec<ScanError>)>;

impl Tree {
    /// The entry at `path`, or the deepest folder above it that is in the tree. The flag is
    /// true for the entry itself. None when `path` is outside the roots.
    pub(crate) fn find(&self, path: &Path) -> Option<(u32, bool)> {
        let (root, rest) = self.roots.iter().find_map(|&r| {
            let name = self.name(&self.nodes[r as usize]);
            Some((r, path.strip_prefix(name).ok()?))
        })?;
        let mut cur = root;
        for part in rest.components() {
            let part = part.as_os_str().to_string_lossy();
            match self.children(cur).find(|(_, n)| *n == part) {
                Some((k, _)) => cur = k,
                None => return Some((cur, false)),
            }
        }
        Some((cur, true))
    }

    fn is_dir(&self, id: u32) -> bool {
        self.get(id).is_some_and(|n| n.kind == EntryKind::Dir)
    }

    /// Takes everything below `id` out of the tree, and its totals out of the folders above.
    fn clear_dir(&mut self, id: u32) {
        let n = self.nodes[id as usize];
        let Some(d) = self.dir(&n).copied() else {
            return;
        };
        for k in self.descendants(id) {
            self.nodes[k as usize].present = false;
        }
        self.dirs[n.ext as usize].kids_len = 0;
        self.bump(
            id,
            Delta {
                files: -(d.files as i64),
                dirs: -(d.dirs as i64),
                logical: -(n.logical as i64),
                allocated: -(n.allocated as i64),
            },
        );
    }

    /// Replaces the children of the folder `id` with what is on disk now. A child that is
    /// still there keeps its id. New folders go to `starts`: they must be read completely.
    fn relist(&mut self, id: u32, dir: &Path, found: Vec<Entry>, starts: &mut Vec<Start>) {
        let mut old: HashMap<String, u32> =
            self.children(id).map(|(k, n)| (n.to_string(), k)).collect();
        let mut kids = Vec::with_capacity(found.len());
        let mut delta = Delta::default();
        for mut e in found {
            let name = e.path.file_name().unwrap_or_default().to_string_lossy();
            let same = old
                .get(name.as_ref())
                .copied()
                .filter(|&k| self.nodes[k as usize].kind == e.kind);
            if let Some(k) = same {
                old.remove(name.as_ref());
                let n = &mut self.nodes[k as usize];
                n.modified = e.modified;
                if e.kind == EntryKind::File {
                    delta.logical += e.logical_size as i64 - n.logical as i64;
                    delta.allocated += e.allocated_size as i64 - n.allocated as i64;
                    (n.logical, n.allocated) = (e.logical_size, e.allocated_size);
                }
                kids.push(k);
                continue;
            }
            let new = self.nodes.len() as u32;
            (e.id, e.parent) = (new, Some(id));
            self.put(&e);
            kids.push(new);
            delta.logical += e.logical_size as i64;
            delta.allocated += e.allocated_size as i64;
            match e.kind {
                EntryKind::File => delta.files += 1,
                EntryKind::Dir => {
                    delta.dirs += 1;
                    starts.push(Start {
                        id: new,
                        path: dir.join(e.path.file_name().unwrap_or_default()),
                        depth: e.depth,
                    });
                }
                EntryKind::Link => {}
            }
        }
        // What is left is not on disk any more.
        for k in old.into_values() {
            let n = self.nodes[k as usize];
            delta.files -= self.files(&n) as i64;
            delta.dirs -= self.dir(&n).map_or(0, |d| d.dirs as i64 + 1);
            delta.logical -= n.logical as i64;
            delta.allocated -= n.allocated as i64;
            for i in self.descendants(k) {
                self.nodes[i as usize].present = false;
            }
            self.nodes[k as usize].present = false;
        }
        let nodes = &self.nodes;
        kids.sort_by_key(|&k| std::cmp::Reverse(nodes[k as usize].allocated));
        let d = self.nodes[id as usize].ext as usize;
        // The old list stays in `kids` as unused room: a new scan takes it away.
        self.dirs[d].kids_at = self.kids.len() as u32;
        self.dirs[d].kids_len = kids.len() as u32;
        self.kids.extend(kids);
        self.bump(id, delta);
    }

    /// Reads the changed folders again. After a cancel, the tree is not complete.
    pub fn refresh(
        &mut self,
        changed: &[Changed],
        opts: &ScanOptions,
        cancel: &AtomicBool,
        mut on_progress: impl FnMut(&Metrics),
    ) -> ScanSummary {
        let start = std::time::Instant::now();
        // Folders to read completely, and folders to list again.
        let (mut whole, mut again) = (Vec::new(), Vec::new());
        for c in changed {
            let Some((id, exact)) = self.find(&c.path) else {
                continue;
            };
            if !self.is_dir(id) {
                continue;
            }
            // A cleanup left files in this folder and did not list them.
            let n = self.nodes[id as usize];
            let hidden = self.kids(&n).is_empty() && self.files(&n) > 0;
            if exact && (c.whole || hidden) {
                whole.push(id);
            } else {
                again.push(id);
            }
        }
        whole.sort_unstable();
        whole.dedup();
        again.sort_unstable();
        again.dedup();
        let mut starts = Vec::new();
        for id in whole {
            // Not there: a folder above it is read completely.
            if self.is_dir(id) {
                self.clear_dir(id);
                let (path, depth) = self.place(id);
                starts.push(Start { id, path, depth });
            }
        }
        again.retain(|&id| self.is_dir(id) && !starts.iter().any(|s| s.id == id));
        let jobs: Vec<(u32, PathBuf, u32)> = again
            .into_iter()
            .map(|id| {
                let (path, depth) = self.place(id);
                (id, path, depth)
            })
            .collect();
        let (next, out) = (AtomicUsize::new(0), Mutex::new(Vec::new()));
        std::thread::scope(|s| {
            for _ in 0..opts.workers.max(1) {
                s.spawn(|| {
                    while let Some((id, path, depth)) = jobs.get(next.fetch_add(1, Relaxed)) {
                        if cancel.load(Relaxed) {
                            break;
                        }
                        let l: Listing = list(path, *depth);
                        out.lock().unwrap().push((*id, path, l));
                    }
                });
            }
        });
        let mut listings = out.into_inner().unwrap();
        // Parents first: a folder that is gone takes its children with it.
        listings.sort_by_key(|l| l.0);
        let mut errors = Vec::new();
        for (id, path, l) in listings {
            if !self.is_dir(id) {
                continue;
            }
            match l {
                Ok((found, bad)) => {
                    errors.extend(bad);
                    self.relist(id, path, found, &mut starts);
                }
                // Deleted after the journal was read. The folder above is in the list too.
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => self.clear_dir(id),
                Err(e) => {
                    self.clear_dir(id);
                    errors.push(ScanError {
                        path: path.clone(),
                        message: e.to_string(),
                    });
                }
            }
        }
        starts.retain(|s| self.is_dir(s.id));
        let mut cancelled = cancel.load(Relaxed);
        if !starts.is_empty() && !cancelled {
            let first = self.nodes.len();
            let ids: Vec<u32> = starts.iter().map(|s| s.id).collect();
            let sum = walk(
                starts,
                first as u32,
                Metrics::default(),
                opts,
                cancel,
                |batch| batch.iter().for_each(|e| self.put(e)),
                &mut on_progress,
            );
            self.link(first);
            for id in ids {
                // `link` gave the totals to the start folder. The folders above need them too.
                let n = self.nodes[id as usize];
                let d = self.dir(&n).copied().unwrap_or_default();
                self.bump(
                    n.parent,
                    Delta {
                        files: d.files as i64,
                        dirs: d.dirs as i64,
                        logical: n.logical as i64,
                        allocated: n.allocated as i64,
                    },
                );
            }
            errors.extend(sum.errors);
            cancelled = sum.cancelled;
        }
        let metrics = self.metrics(errors.len() as u64, start.elapsed());
        on_progress(&metrics);
        ScanSummary {
            metrics,
            cancelled,
            errors,
            note: Some(format!("{} changed folders read again.", changed.len())),
        }
    }

    fn place(&self, id: u32) -> (PathBuf, u32) {
        let depth = self.ancestors(id).map_or(0, |a| a.len() as u32 - 1);
        (self.path(id).unwrap_or_default(), depth)
    }

    /// The totals of the whole tree.
    fn metrics(&self, errors: u64, time: std::time::Duration) -> Metrics {
        let mut m = Metrics {
            errors,
            elapsed_ms: time.as_millis() as u64,
            ..Metrics::default()
        };
        for &r in &self.roots {
            let n = self.nodes[r as usize];
            let d = self.dir(&n).copied().unwrap_or_default();
            m.files += d.files as u64;
            m.dirs += d.dirs as u64 + 1;
            m.logical_bytes += n.logical;
            m.allocated_bytes += n.allocated;
        }
        m.skipped = self
            .nodes
            .iter()
            .filter(|n| n.present && n.kind == EntryKind::Link)
            .count() as u64;
        m
    }
}
