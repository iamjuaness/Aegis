//! Storage Insights: snapshots of scans, comparison, trends, alerts. Read-only: this module
//! never changes a file on disk.
use aegis_analyzer::Tree;
use aegis_storage::{DirSize, SnapshotRow};
use serde::Serialize;
use std::collections::{HashMap, HashSet};

/// Folders deeper than this are not saved.
const MAX_DEPTH: usize = 8;
/// Smaller folders are not saved in a real snapshot.
pub const MIN_DIR_BYTES: u64 = 16 << 20;
/// Largest number of folders in one snapshot.
const MAX_DIRS: usize = 1000;
/// Largest number of files in one snapshot.
const MAX_FILES: usize = 200;

/// What a snapshot keeps from a tree: totals, the large folders and the large files.
pub fn capture(tree: &Tree, min_bytes: u64) -> (u64, u64, Vec<DirSize>) {
    let (mut files, mut bytes) = (0u64, 0u64);
    for &r in tree.roots() {
        if let Some(n) = tree.node(r) {
            files += n.files as u64;
            bytes += n.allocated;
        }
    }
    let mut dirs = Vec::new();
    // State: the path of the parent and its depth. A root's name is its full path.
    tree.walk(&(String::new(), 0usize), |id, name, (parent, depth)| {
        let n = tree.node(id)?;
        if n.kind != aegis_scanner::EntryKind::Dir {
            return None;
        }
        let path = if *depth == 0 {
            name.to_string()
        } else {
            format!(
                "{}{}{}",
                parent.trim_end_matches(std::path::MAIN_SEPARATOR),
                std::path::MAIN_SEPARATOR,
                name
            )
        };
        // Children are never larger than their parent: a small folder ends the branch.
        if n.allocated < min_bytes {
            return None;
        }
        dirs.push(DirSize {
            path: path.clone(),
            bytes: n.allocated,
            files: n.files as u64,
            is_file: false,
        });
        (*depth < MAX_DEPTH).then_some((path, depth + 1))
    });
    dirs.sort_by_key(|d| std::cmp::Reverse(d.bytes));
    dirs.truncate(MAX_DIRS);
    // The size on disk: a sparse file can have a much larger logical size.
    let mut large: Vec<(u64, u32)> = tree
        .files_at_least(min_bytes)
        .into_iter()
        .filter_map(|(id, _)| Some((tree.brief(id)?.1, id)))
        .filter(|f| f.0 >= min_bytes)
        .collect();
    large.sort_by_key(|f| std::cmp::Reverse(f.0));
    dirs.extend(large.into_iter().take(MAX_FILES).filter_map(|(bytes, id)| {
        Some(DirSize {
            path: tree.path(id)?.to_string_lossy().into_owned(),
            bytes,
            files: 1,
            is_file: true,
        })
    }));
    (files, bytes, dirs)
}

/// Size change of one folder or file between two snapshots. A missing side is 0.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Change {
    pub path: String,
    pub before: u64,
    pub after: u64,
    pub delta: i64,
    pub is_file: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Diff {
    pub from: SnapshotRow,
    pub to: SnapshotRow,
    /// Largest absolute change first.
    pub changes: Vec<Change>,
}

fn depth(path: &str) -> usize {
    std::path::Path::new(path).components().count()
}

/// What one snapshot can tell about a path that it does not have.
struct Cover {
    /// Folders below this depth are not in the snapshot.
    depth: usize,
    has_files: bool,
    /// Smallest folder and file of a list that was full: a missing item can be this large.
    dir_floor: u64,
    file_floor: u64,
}

impl Cover {
    fn of(list: &[DirSize]) -> Cover {
        let floor = |file: bool, max: usize| {
            let of_kind = || list.iter().filter(move |d| d.is_file == file);
            let full = of_kind().count() >= max;
            let least = of_kind().map(|d| d.bytes).min().unwrap_or(0);
            if full {
                least.max(MIN_DIR_BYTES)
            } else {
                MIN_DIR_BYTES
            }
        };
        Cover {
            depth: list
                .iter()
                .filter(|d| !d.is_file)
                .map(|d| depth(&d.path))
                .max()
                .unwrap_or(0),
            has_files: list.iter().any(|d| d.is_file),
            dir_floor: floor(false, MAX_DIRS),
            file_floor: floor(true, MAX_FILES),
        }
    }

    /// True when an item of `size` bytes would be in the snapshot, so its absence is a fact.
    fn proves_absent(&self, d: &DirSize) -> bool {
        if d.is_file {
            self.has_files && d.bytes > self.file_floor
        } else {
            depth(&d.path) <= self.depth && d.bytes > self.dir_floor
        }
    }
}

/// Folders and files that changed between `old` and `new`, largest change first. A folder is
/// left out when one item in it explains its change: the user sees the cause and not all the
/// folders above it.
// shortcut: an item that crosses MIN_DIR_BYTES shows its full size as the change. The error is
// 16 MiB or less.
pub fn compare(old: &[DirSize], new: &[DirSize]) -> Vec<Change> {
    let by_path = |l: &'_ [DirSize]| -> HashMap<String, DirSize> {
        l.iter().map(|d| (d.path.clone(), d.clone())).collect()
    };
    let (before, after) = (by_path(old), by_path(new));
    let (cover_old, cover_new) = (Cover::of(old), Cover::of(new));
    let mut out: Vec<Change> = before
        .keys()
        .chain(after.keys())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .filter_map(|p| {
            let (b, a) = (before.get(p), after.get(p));
            let known = match (b, a) {
                (None, Some(a)) => cover_old.proves_absent(a),
                (Some(b), None) => cover_new.proves_absent(b),
                _ => true,
            };
            let is_file = b.or(a)?.is_file;
            let (b, a) = (b.map_or(0, |d| d.bytes), a.map_or(0, |d| d.bytes));
            (known && a != b).then(|| Change {
                path: p.clone(),
                before: b,
                after: a,
                delta: a as i64 - b as i64,
                is_file,
            })
        })
        .collect();
    let delta: HashMap<&str, i64> = out.iter().map(|c| (c.path.as_str(), c.delta)).collect();
    let mut explained = HashSet::new();
    for c in &out {
        for up in std::path::Path::new(&c.path).ancestors().skip(1) {
            let Some(up) = up.to_str() else { continue };
            // The item has 90% or more of the change of the folder.
            if delta.get(up).is_some_and(|d| {
                d.signum() == c.delta.signum() && c.delta.abs() / 9 >= d.abs() / 10
            }) {
                explained.insert(up.to_string());
            }
        }
    }
    out.retain(|c| !explained.contains(&c.path));
    out.sort_by_key(|c| std::cmp::Reverse(c.delta.unsigned_abs()));
    out
}

/// Limits for the alerts. Defaults are in `Default`.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Limits {
    /// A folder that grows by this many bytes since the previous snapshot raises an alert.
    pub growth_bytes: u64,
    /// Free space under this percentage of the volume raises an alert.
    pub low_free_pct: u8,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            growth_bytes: 1 << 30,
            low_free_pct: 10,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Alert {
    /// A folder grew by `delta` bytes since the previous snapshot.
    Growth {
        path: String,
        delta: u64,
        after: u64,
    },
    /// The volume has `free_pct` percent free space.
    LowSpace { free_pct: u8 },
    /// At the current rate, the volume is full in `days` days.
    FillingUp { days: u32 },
}

/// Growth per day of the used space of a volume, in bytes. None when there is no time span or
/// the volume does not fill up. Uses the oldest and the newest snapshot (oldest first).
pub fn days_to_full(oldest_first: &[SnapshotRow]) -> Option<u32> {
    let (a, b) = (oldest_first.first()?, oldest_first.last()?);
    let secs = b.taken_at.checked_sub(a.taken_at).filter(|s| *s > 0)?;
    let used = |s: &SnapshotRow| s.volume_total.saturating_sub(s.volume_free) as f64;
    let rate = (used(b) - used(a)) / secs as f64;
    (rate > 0.0 && b.volume_total > 0).then(|| (b.volume_free as f64 / rate / 86_400.0) as u32)
}

/// Alerts for the newest snapshot. `history` is the snapshots of the same root, newest first.
/// `changes` is the comparison with the previous one (empty when there is none).
pub fn alerts(history: &[SnapshotRow], changes: &[Change], lim: &Limits) -> Vec<Alert> {
    let mut out = Vec::new();
    let Some(cur) = history.first() else {
        return out;
    };
    for c in changes
        .iter()
        .filter(|c| c.delta > 0 && c.delta as u64 >= lim.growth_bytes)
    {
        out.push(Alert::Growth {
            path: c.path.clone(),
            delta: c.delta as u64,
            after: c.after,
        });
    }
    if cur.volume_total > 0 {
        let pct = (cur.volume_free as u128 * 100 / cur.volume_total as u128) as u8;
        if pct < lim.low_free_pct {
            out.push(Alert::LowSpace { free_pct: pct });
        }
    }
    let mut asc: Vec<_> = history.iter().take(30).cloned().collect();
    asc.reverse();
    if let Some(days) = days_to_full(&asc).filter(|d| *d <= 30) {
        out.push(Alert::FillingUp { days });
    }
    out
}

/// Saves the totals and the large folders of a complete scan for the history.
pub fn save(db: &std::sync::Mutex<aegis_storage::Storage>, scan: i64, label: &str, tree: &Tree) {
    let (files, bytes, dirs) = capture(tree, MIN_DIR_BYTES);
    let root = tree.roots().first().and_then(|r| tree.path(*r));
    let (volume_total, volume_free) = root.map_or((0, 0), |r| volume_of(&r));
    let row = SnapshotRow {
        id: 0,
        root: label.into(),
        taken_at: crate::now() as i64,
        files,
        bytes,
        volume_total,
        volume_free,
    };
    if let Ok(mut d) = db.lock() {
        let _ = d.add_snapshot(Some(scan), &row, &dirs);
        let _ = d.prune_snapshots(200);
    }
}

/// Free space of the volume that holds `root`: the volume with the longest mount point that
/// is a prefix of the root.
pub fn volume_of(root: &std::path::Path) -> (u64, u64) {
    use aegis_platform::Platform;
    // Scan roots are canonical: on Windows they carry the verbatim prefix, mount points do not.
    let root = aegis_security::plain(root);
    aegis_platform::NativePlatform
        .volumes()
        .into_iter()
        .filter(|v| root.starts_with(&v.mount_point))
        .max_by_key(|v| v.mount_point.as_os_str().len())
        .map_or((0, 0), |v| (v.total_bytes, v.available_bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(p: &str, b: u64) -> DirSize {
        DirSize {
            path: p.into(),
            bytes: b,
            files: 1,
            is_file: false,
        }
    }
    fn snap(t: i64, free: u64) -> SnapshotRow {
        SnapshotRow {
            id: t,
            root: "r".into(),
            taken_at: t,
            files: 0,
            bytes: 0,
            volume_total: 1000,
            volume_free: free,
        }
    }

    #[cfg(windows)]
    #[test]
    fn volume_of_accepts_the_verbatim_prefix() {
        let c = std::fs::canonicalize(std::env::temp_dir()).unwrap();
        assert!(c.to_string_lossy().starts_with(r"\\?\"));
        assert!(volume_of(&c).0 > 0);
    }

    #[test]
    fn capture_keeps_large_folders_only() {
        use aegis_analyzer::TreeBuilder;
        use aegis_scanner::{Entry, EntryKind::*};
        let e = |id, parent, path: &str, kind, size: u64| Entry {
            id,
            parent,
            path: path.into(),
            kind,
            depth: 0,
            logical_size: size,
            allocated_size: size,
            identity: None,
            shared: false,
            modified: 0,
        };
        let mut b = TreeBuilder::default();
        for x in [
            e(0, None, "/r", Dir, 0),
            e(1, Some(0), "/r/big", Dir, 0),
            e(2, Some(1), "/r/big/f", File, 500),
            e(3, Some(0), "/r/small", Dir, 0),
            e(4, Some(3), "/r/small/f", File, 5),
        ] {
            b.push(&x);
        }
        let (files, bytes, dirs) = capture(&b.finish(), 100);
        assert_eq!((files, bytes), (2, 505));
        let paths: Vec<_> = dirs
            .iter()
            .map(|d| (d.path.replace('\\', "/"), d.is_file))
            .collect();
        let paths: Vec<_> = paths.iter().map(|(p, f)| (p.as_str(), *f)).collect();
        assert_eq!(
            paths,
            [("/r", false), ("/r/big", false), ("/r/big/f", true)]
        );
    }

    const G: u64 = 1 << 30;

    #[test]
    fn compare_orders_by_size_of_change_and_sees_new_and_gone() {
        let old = [d("a", 10 * G), d("b", 5 * G), d("same", 9)];
        let new = [d("a", 40 * G), d("c", 7 * G), d("same", 9)];
        let c = compare(&old, &new);
        let got: Vec<_> = c
            .iter()
            .map(|c| (c.path.as_str(), c.delta / G as i64))
            .collect();
        assert_eq!(got, [("a", 30), ("c", 7), ("b", -5)]);
    }

    #[test]
    fn compare_shows_the_cause_and_not_the_folders_above_it() {
        let file = |p, b| DirSize {
            is_file: true,
            ..d(p, b)
        };
        let old = [
            d("/r", 50 * G),
            d("/r/x", 9 * G),
            d("/r/y", 9 * G),
            file("/r/x/f", G),
        ];
        let new = [
            d("/r", 65 * G),
            d("/r/x", 19 * G),
            d("/r/y", 14 * G),
            file("/r/x/f", 11 * G),
        ];
        let c = compare(&old, &new);
        let got: Vec<_> = c.iter().map(|c| (c.path.as_str(), c.is_file)).collect();
        // `/r` stays: none of its items has almost all of its change.
        assert_eq!(got, [("/r", false), ("/r/x/f", true), ("/r/y", false)]);
    }

    #[test]
    fn compare_does_not_guess_what_an_old_snapshot_did_not_keep() {
        let file = |p, b| DirSize {
            is_file: true,
            ..d(p, b)
        };
        // The old snapshot has no files and no folders below `/r/x`.
        let old = [d("/r", 50 * G), d("/r/x", 30 * G)];
        let new = [
            d("/r", 50 * G),
            d("/r/x", 30 * G),
            d("/r/x/deep", 20 * G),
            file("/r/f", 9 * G),
        ];
        assert_eq!(compare(&old, &new), []);
    }

    #[test]
    fn growth_and_low_space_alerts() {
        let h = [snap(2, 50), snap(1, 50)];
        let ch = compare(&[d("a", 1)], &[d("a", 2 * G)]);
        let a = alerts(&h, &ch, &Limits::default());
        assert!(matches!(&a[0], Alert::Growth { path, .. } if path == "a"));
        assert!(a.contains(&Alert::LowSpace { free_pct: 5 }));
        // Same free space twice: it does not fill up.
        assert!(!a.iter().any(|x| matches!(x, Alert::FillingUp { .. })));
    }

    #[test]
    fn forecast_uses_the_rate_of_used_space() {
        // 100 bytes used per day, 700 free: 7 days.
        let s = [snap(0, 800), snap(86_400, 700)];
        assert_eq!(days_to_full(&s), Some(7));
        assert_eq!(days_to_full(&[snap(0, 700), snap(86_400, 800)]), None);
        assert_eq!(days_to_full(&[snap(0, 700)]), None);
    }
}
