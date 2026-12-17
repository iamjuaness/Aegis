//! Measures a scan that fills the analyzer tree, like the application does.
//! Use: `cargo run --release -p aegis-application --example bench_tree -- C:\Windows`
use std::{path::PathBuf, sync::atomic::AtomicBool, time::Instant};

fn main() {
    let root = PathBuf::from(std::env::args().nth(1).expect("usage: bench_tree <path>"));
    let t0 = Instant::now();
    let mut tree = aegis_analyzer::TreeBuilder::default();
    let s = aegis_scanner::scan(
        &[root],
        &Default::default(),
        &AtomicBool::new(false),
        |b| b.iter().for_each(|e| tree.push(e)),
        |_| {},
    )
    .unwrap();
    let scanned = t0.elapsed();
    let tree = tree.finish();
    println!(
        "entries {} scan+push {:?} finish {:?} nodes {}",
        s.metrics.files + s.metrics.dirs,
        scanned,
        t0.elapsed() - scanned,
        tree.len()
    );
}
