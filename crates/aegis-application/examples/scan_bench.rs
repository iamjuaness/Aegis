//! Measures a complete scan, the hard link check, and a second scan of the same location.
//! Usage: cargo run --release -p aegis-application --example scan_bench -- <folder>
use aegis_application::scan;
use std::{path::PathBuf, sync::atomic::AtomicBool, time::Instant};

fn main() {
    let root = PathBuf::from(std::env::args().nth(1).expect("give a folder"));
    let roots = [std::fs::canonicalize(root).unwrap()];
    let go = AtomicBool::new(false);
    let mut last = None;
    for _ in 0..2 {
        let (start, mut read) = (Instant::now(), None);
        let done = scan::run(
            &roots,
            last.take(),
            &Default::default(),
            &go,
            |_| {},
            || read = Some(start.elapsed()),
        )
        .unwrap();
        println!(
            "read {:?}, total {:?}, files {}, changed folders {:?}",
            read.unwrap_or_default(),
            start.elapsed(),
            done.summary.metrics.files,
            done.changed
        );
        let r = aegis_application::intelligence::run(&done.tree);
        let sum = |f: fn(&aegis_application::intelligence::Finding) -> u64| {
            r.findings.iter().map(f).sum::<u64>() >> 20
        };
        println!(
            "findings: {} MiB on disk, {} MiB can be free",
            sum(|f| f.allocated),
            sum(|f| f.reclaimable)
        );
        last = done.next.map(|n| (done.tree, n));
    }
}
