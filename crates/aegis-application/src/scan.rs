//! One scan, from the disk to a tree that is ready to use. It reads the complete location, or
//! only the folders that changed when the tree of the last scan is still in memory.
use crate::{error::Result, intelligence, logging};
use aegis_analyzer::{Tree, TreeBuilder};
use aegis_scanner::{changes, mark, Mark, Metrics, ScanError, ScanOptions, ScanSummary};
use std::{
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
};

/// What the next scan of the same location needs to read only the changes.
#[derive(Debug)]
pub struct Baseline {
    root: PathBuf,
    /// Position of the journal before the scan started.
    mark: Mark,
    errors: Vec<ScanError>,
}

pub struct Done {
    pub tree: Tree,
    pub summary: ScanSummary,
    /// Folders that an incremental scan read again. None for a complete scan.
    pub changed: Option<usize>,
    /// None after a cancel, and on a volume without a journal.
    pub next: Option<Baseline>,
}

/// Scans `roots`. `last` is the result of the last complete scan. `on_analyzing` runs when the
/// disk is read and only the totals and the hard link check are left.
pub fn run(
    roots: &[PathBuf],
    last: Option<(Tree, Baseline)>,
    opts: &ScanOptions,
    cancel: &AtomicBool,
    mut on_progress: impl FnMut(&Metrics),
    on_analyzing: impl FnOnce(),
) -> Result<Done> {
    // Before the scan: a change during the scan is then in the next one.
    let start = match roots {
        [r] => mark(r),
        _ => None,
    };
    let last = last.filter(|(_, b)| roots == std::slice::from_ref(&b.root));
    let quick = last.and_then(|(mut tree, b)| match changes(&b.mark) {
        Ok(ch) => {
            let mut s = tree.refresh(&ch, opts, cancel, &mut on_progress);
            // A folder that did not open last time does not open now, if it is still there.
            let old = b.errors.into_iter().filter(|e| {
                std::fs::symlink_metadata(&e.path).is_ok()
                    && !s.errors.iter().any(|n| n.path == e.path)
            });
            let old: Vec<_> = old.collect();
            s.errors.extend(old);
            s.metrics.errors = s.errors.len() as u64;
            Some((tree, s, ch.len()))
        }
        Err(e) => {
            logging::info(&format!("complete scan: {e}"));
            None
        }
    });
    let (tree, summary, changed) = match quick {
        Some((t, s, n)) => (t, s, Some(n)),
        None => {
            let mut b = TreeBuilder::default();
            let push = |l: Vec<aegis_scanner::Entry>| l.iter().for_each(|e| b.push(e));
            let s = aegis_scanner::scan(roots, opts, cancel, push, &mut on_progress)?;
            on_analyzing();
            return finish(roots, b.finish(), s, None, start, cancel);
        }
    };
    on_analyzing();
    finish(roots, tree, summary, changed, start, cancel)
}

fn finish(
    roots: &[PathBuf],
    mut tree: Tree,
    summary: ScanSummary,
    changed: Option<usize>,
    start: Option<Mark>,
    cancel: &AtomicBool,
) -> Result<Done> {
    if !summary.cancelled {
        let report = intelligence::run(&tree);
        intelligence::check_links(&mut tree, &report, cancel);
    }
    let next = start
        .filter(|_| !summary.cancelled && !cancel.load(Ordering::Relaxed))
        .map(|mark| Baseline {
            root: roots[0].clone(),
            mark,
            errors: summary.errors.clone(),
        });
    Ok(Done {
        tree,
        summary,
        changed,
        next,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_second_scan_reads_only_the_changes() {
        let d = std::env::temp_dir().join(format!("aegis-scan-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("a")).unwrap();
        std::fs::write(d.join("a/f"), [1u8; 100]).unwrap();
        let roots = [std::fs::canonicalize(&d).unwrap()];
        let go = AtomicBool::new(false);
        let scan = |last| run(&roots, last, &Default::default(), &go, |_| {}, || {}).unwrap();
        let one = scan(None);
        assert_eq!((one.changed, one.summary.metrics.files), (None, 1));
        std::fs::write(d.join("a/g"), [1u8; 50]).unwrap();
        // Linux has no journal: each scan is complete there.
        assert_eq!(one.next.is_some(), cfg!(windows));
        let two = scan(one.next.map(|n| (one.tree, n)));
        assert_eq!(two.changed.is_some(), cfg!(windows));
        assert_eq!(two.summary.metrics.files, 2);
        assert_eq!(two.summary.metrics.logical_bytes, 150);
        // Another location needs a complete scan.
        let sub = [roots[0].join("a")];
        let last = two.next.map(|n| (two.tree, n));
        let three = run(&sub, last, &Default::default(), &go, |_| {}, || {}).unwrap();
        assert_eq!((three.changed, three.summary.metrics.files), (None, 2));
        std::fs::remove_dir_all(d).unwrap();
    }
}
