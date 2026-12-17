//! Measures the scanner on one path.
//! Use: `cargo run --release -p aegis-scanner --example bench -- C:\Windows [workers]`
use std::{path::PathBuf, sync::atomic::AtomicBool};

fn main() {
    let root = PathBuf::from(std::env::args().nth(1).expect("usage: bench <path>"));
    let mut opts = aegis_scanner::ScanOptions::default();
    if let Some(w) = std::env::args().nth(2) {
        opts.workers = w.parse().expect("workers must be a number");
    }
    let s = aegis_scanner::scan(&[root], &opts, &AtomicBool::new(false), |_| {}, |_| {}).unwrap();
    println!("{:#?}", s.metrics);
}
