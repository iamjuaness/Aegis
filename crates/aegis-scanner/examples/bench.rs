//! Measures the scanner on one path.
//! Use: `cargo run --release -p aegis-scanner --example bench -- C:\Windows`
use std::{path::PathBuf, sync::atomic::AtomicBool};

fn main() {
    let root = PathBuf::from(std::env::args().nth(1).expect("usage: bench <path>"));
    let s = aegis_scanner::scan(
        &[root],
        &Default::default(),
        &AtomicBool::new(false),
        |_| {},
        |_| {},
    )
    .unwrap();
    println!("{:#?}", s.metrics);
}
