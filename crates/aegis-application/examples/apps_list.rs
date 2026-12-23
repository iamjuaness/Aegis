//! Shows the installed programs with their data, and the data of removed programs. Read only.
//! Usage: cargo run --release -p aegis-application --example apps_list -- <AppData folder>
use aegis_application::{apps, intelligence, leftover, scan};
use aegis_providers::apps::Programs;
use std::{path::PathBuf, sync::atomic::AtomicBool, time::Instant};

fn main() {
    let root = PathBuf::from(std::env::args().nth(1).expect("give a folder"));
    let roots = [std::fs::canonicalize(root).unwrap()];
    let go = AtomicBool::new(false);
    let done = scan::run(&roots, None, &Default::default(), &go, |_| {}, || {}).unwrap();
    let env = intelligence::native_env();
    let start = Instant::now();
    let programs = Programs::native();
    println!("inventory: {:?}", start.elapsed());
    let start = Instant::now();
    let list = apps::overview(Some(&done.tree), &env, &programs);
    println!("{} programs, overview {:?}", list.len(), start.elapsed());
    for a in list.iter().filter(|a| !a.data.is_empty()) {
        println!("{} {}", a.program.name, a.program.version);
        for d in &a.data {
            let button = if d.removable { "remove" } else { "keep" };
            println!(
                "    {:>7} MiB {button:6} {}",
                d.allocated >> 20,
                d.path.display()
            );
        }
    }
    for a in list.iter().filter(|a| !a.can_uninstall) {
        println!("no uninstaller: {}", a.program.name);
    }
    let start = Instant::now();
    let report = intelligence::run(&done.tree);
    println!("report {:?}", start.elapsed());
    for f in report.findings.iter().filter(|f| f.rule == leftover::RULE) {
        println!(
            "{:>7} MiB {} {:?}",
            f.allocated >> 20,
            f.path.display(),
            f.evidence[1]
        );
    }
}
