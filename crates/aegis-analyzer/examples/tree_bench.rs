//! Measures tree build and query times on one path.
//! Use: `cargo run --release -p aegis-analyzer --example tree_bench -- C:\`
use aegis_analyzer::{Metric, Query, TreeBuilder};
use std::{path::PathBuf, sync::atomic::AtomicBool, time::Instant};

fn main() {
    let root = PathBuf::from(std::env::args().nth(1).expect("usage: tree_bench <path>"));
    let mut b = TreeBuilder::default();
    let t0 = Instant::now();
    let s = aegis_scanner::scan(
        &[root],
        &Default::default(),
        &AtomicBool::new(false),
        |batch| batch.iter().for_each(|e| b.push(e)),
        |_| {},
    )
    .unwrap();
    println!(
        "scan+push: {:?}, entries {}",
        t0.elapsed(),
        s.metrics.files + s.metrics.dirs
    );
    let t = Instant::now();
    let tree = b.finish();
    println!("finish: {:?}, nodes {}", t.elapsed(), tree.len());
    let r = tree.roots()[0];
    let time = |name: &str, f: &dyn Fn()| {
        let t = Instant::now();
        f();
        println!("{name}: {:?}", t.elapsed());
    };
    time("children", &|| {
        tree.query(&Query {
            node: r,
            limit: 100,
            ..Default::default()
        });
    });
    time("search 'log'", &|| {
        let p = tree.query(&Query {
            node: r,
            search: "log".into(),
            limit: 100,
            ..Default::default()
        });
        println!("  matches {}", p.unwrap().total);
    });
    time("filter dll", &|| {
        tree.query(&Query {
            node: r,
            exts: vec!["dll".into()],
            limit: 100,
            ..Default::default()
        });
    });
    time("treemap d3", &|| {
        tree.treemap(r, 3, 30, Metric::Allocated);
    });
    time("stats", &|| {
        tree.stats(r, 500);
    });
}
