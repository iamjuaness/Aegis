//! Measures the scanner on one path.
//! Use: `cargo run --release -p aegis-scanner --example bench -- C:\Windows [workers] [walk]`
//! A whole volume (`C:\`) uses the MFT with administrator rights. `walk` forces the walk.
use std::{path::PathBuf, sync::atomic::AtomicBool};

fn main() {
    let root = PathBuf::from(std::env::args().nth(1).expect("usage: bench <path>"));
    let mut opts = aegis_scanner::ScanOptions::default();
    if let Some(w) = std::env::args().nth(2) {
        opts.workers = w.parse().expect("workers must be a number");
    }
    opts.use_mft = std::env::args().nth(3).as_deref() != Some("walk");
    let s = aegis_scanner::scan(&[root], &opts, &AtomicBool::new(false), |_| {}, |_| {}).unwrap();
    println!("{:#?}\n{:?}", s.metrics, s.note);
}
