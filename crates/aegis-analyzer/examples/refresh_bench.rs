//! Measures a complete scan and then an incremental one, and compares their totals.
//! Use: `cargo run --release -p aegis-analyzer --example refresh_bench -- C:\Users`
use aegis_analyzer::TreeBuilder;
use std::{path::PathBuf, sync::atomic::AtomicBool, time::Instant};

fn main() {
    let root = PathBuf::from(
        std::env::args()
            .nth(1)
            .expect("usage: refresh_bench <path>"),
    );
    let root = std::fs::canonicalize(root).unwrap();
    let (opts, go) = (Default::default(), AtomicBool::new(false));
    let mark = aegis_scanner::mark(&root).expect("this volume has no journal");
    let mut b = TreeBuilder::default();
    let t = Instant::now();
    aegis_scanner::scan(
        std::slice::from_ref(&root),
        &opts,
        &go,
        |l| l.iter().for_each(|e| b.push(e)),
        |_| {},
    )
    .unwrap();
    let mut tree = b.finish();
    println!("complete: {:?}, {} entries", t.elapsed(), tree.len());
    let t = Instant::now();
    let ch = aegis_scanner::changes(&mark).unwrap();
    println!("journal: {:?}, {} folders", t.elapsed(), ch.len());
    let s = tree.refresh(&ch, &opts, &go, |_| {});
    println!("incremental: {:?}\n{:?}", t.elapsed(), s.metrics);
}
