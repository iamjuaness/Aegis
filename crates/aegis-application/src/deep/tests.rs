use super::*;
use crate::cleanup::{execute, plan, restore, CleanMethod, Context};
use crate::intelligence::analyze;
use aegis_analyzer::TreeBuilder;
use aegis_rules::{Catalog, Os};
use aegis_storage::Storage;
use std::{
    fs,
    path::PathBuf,
    sync::atomic::AtomicBool,
    sync::Mutex,
    time::{Duration, SystemTime},
};

fn write(p: &Path, n: usize) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, vec![7u8; n]).unwrap();
}

fn age(p: &Path, days: u64) {
    let f = fs::File::options().write(true).open(p).unwrap();
    f.set_modified(SystemTime::now() - Duration::from_secs(days * DAY))
        .unwrap();
}

struct Home {
    home: PathBuf,
    env: Env,
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.home);
    }
}

/// home/: proj/{Cargo.toml,src/m.rs,target/debug/x.bin}, web/{package.json,node_modules/m/i.js},
/// bare/target/y.bin (no marker), Downloads/{old.iso (90 days), new.zip, small.txt (90 days)}
fn home(name: &str) -> Home {
    let raw = std::env::temp_dir().join(format!("aegis-deep-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&raw);
    fs::create_dir_all(&raw).unwrap();
    let home = fs::canonicalize(&raw).unwrap();
    write(&home.join("proj/Cargo.toml"), 10);
    write(&home.join("proj/src/m.rs"), 10);
    write(&home.join("proj/target/debug/x.bin"), 5000);
    write(&home.join("web/package.json"), 10);
    write(&home.join("web/node_modules/m/i.js"), 3000);
    write(&home.join("bare/target/y.bin"), 4000);
    write(&home.join(".hidden/proj/Cargo.toml"), 10);
    write(&home.join(".hidden/proj/target/z.bin"), 4000);
    write(&home.join("Downloads/old.iso"), 2 << 20);
    write(&home.join("Downloads/new.zip"), 2 << 20);
    write(&home.join("Downloads/small.txt"), 100);
    age(&home.join("Downloads/old.iso"), 90);
    age(&home.join("Downloads/small.txt"), 90);
    let env = Env {
        os: Os::current(),
        dirs: [("home".to_string(), home.clone())].into(),
    };
    Home { home, env }
}

fn tree(roots: &[PathBuf]) -> aegis_analyzer::Tree {
    let mut b = TreeBuilder::default();
    aegis_scanner::scan(
        roots,
        &Default::default(),
        &AtomicBool::new(false),
        |batch| batch.iter().for_each(|e| b.push(e)),
        |_| {},
    )
    .unwrap();
    b.finish()
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

fn rules(found: &[Finding]) -> Vec<(String, String)> {
    let mut v: Vec<_> = found
        .iter()
        .map(|f| {
            (
                f.rule.clone(),
                f.path.file_name().unwrap().to_string_lossy().into_owned(),
            )
        })
        .collect();
    v.sort();
    v
}

#[test]
fn finds_build_folders_and_old_downloads() {
    let h = home("find");
    let t = tree(std::slice::from_ref(&h.home));
    let found = detect(&t, &h.env, now());
    assert_eq!(
        rules(&found),
        [
            ("deep.artifact.node-modules", "node_modules"),
            ("deep.artifact.target", "target"),
            ("deep.download", "old.iso"),
        ]
        .map(|(a, b)| (a.to_string(), b.to_string()))
    );
    // A folder without a project file, a hidden folder, a recent download and a small one stay out.
    let target = found
        .iter()
        .find(|f| f.rule == "deep.artifact.target")
        .unwrap();
    assert!(target.path.ends_with("proj/target") || target.path.ends_with(r"proj\target"));
    assert!(target
        .evidence
        .iter()
        .any(|e| matches!(e, Evidence::Project { marker } if marker == "Cargo.toml")));
    let old = found.iter().find(|f| f.rule == "deep.download").unwrap();
    assert!(old
        .evidence
        .iter()
        .any(|e| matches!(e, Evidence::Idle { days } if (89..=91).contains(days))));
}

#[test]
fn finds_them_when_the_scan_root_is_inside_home() {
    let h = home("root");
    let proj = tree(&[h.home.join("proj")]);
    assert_eq!(rules(&detect(&proj, &h.env, now())).len(), 1);
    let dl = tree(&[h.home.join("Downloads")]);
    assert_eq!(rules(&detect(&dl, &h.env, now()))[0].0, "deep.download");
    // Hidden folders stay out even as a scan root.
    assert!(detect(&tree(&[h.home.join(".hidden")]), &h.env, now()).is_empty());
}

#[test]
fn a_large_old_file_needs_review_and_is_never_recommended() {
    let h = home("old");
    let big = h.home.join("Documents/big.bin");
    fs::create_dir_all(big.parent().unwrap()).unwrap();
    let mut f = fs::File::create(&big).unwrap();
    // Real data: a sparse file (set_len) has no allocated size on Linux.
    let chunk = vec![1u8; 1 << 20];
    for _ in 0..(OLD_FILE_MIN_BYTES >> 20) {
        std::io::Write::write_all(&mut f, &chunk).unwrap();
    }
    f.set_modified(SystemTime::now() - Duration::from_secs(400 * DAY))
        .unwrap();
    drop(f);
    let found = detect(&tree(std::slice::from_ref(&h.home)), &h.env, now());
    let old = found
        .iter()
        .find(|f| f.rule == "deep.old-file")
        .expect("old file");
    assert_eq!(old.safety, SafetyClass::Review);
    assert!(!old.recommended);
}

struct Run {
    cat: Catalog,
    ctx: Context,
    db: Mutex<Storage>,
}

fn run_for(h: &Home) -> (Run, crate::intelligence::Report) {
    let cat = Catalog::parse(1, &[]).unwrap();
    let aegis = h.home.join(".aegis");
    fs::create_dir_all(aegis.join("Quarantine")).unwrap();
    let ctx = Context {
        quarantine: fs::canonicalize(aegis.join("Quarantine")).unwrap(),
        keep: vec![aegis],
        roots: vec![h.home.clone()],
        env: Env {
            os: h.env.os,
            dirs: h.env.dirs.clone(),
        },
        apps: Vec::new(),
    };
    let report = analyze(
        &tree(std::slice::from_ref(&h.home)),
        &cat,
        &ctx.env,
        Vec::new(),
    );
    (
        Run {
            cat,
            ctx,
            db: Mutex::new(Storage::open_in_memory().unwrap()),
        },
        report,
    )
}

fn node(report: &crate::intelligence::Report, rule: &str) -> u32 {
    report
        .findings
        .iter()
        .find(|f| f.rule == rule)
        .unwrap()
        .node
}

#[test]
fn quarantine_moves_the_item_itself_and_restore_brings_it_back() {
    let h = home("q");
    let (r, report) = run_for(&h);
    let nodes = [
        node(&report, "deep.artifact.target"),
        node(&report, "deep.download"),
    ];
    let id = r.db.lock().unwrap().create_plan("quarantine").unwrap();
    let p = plan(&r.cat, &r.ctx, &report, &nodes, CleanMethod::Quarantine, id);
    assert!(p.ops.iter().all(|o| o.denied.is_none()), "{:?}", p.ops);
    let res = execute(&r.cat, &r.ctx, &r.db, &p, |_| {});
    assert_eq!(res.status, "Completed", "{res:?}");
    assert!(!h.home.join("proj/target").exists());
    assert!(!h.home.join("Downloads/old.iso").exists());
    assert!(h.home.join("proj/Cargo.toml").exists());

    for o in &res.ops {
        let back = restore(&r.ctx, &r.db, o.id).unwrap();
        assert_eq!(back.failed, 0);
    }
    assert_eq!(
        fs::read(h.home.join("proj/target/debug/x.bin"))
            .unwrap()
            .len(),
        5000
    );
    assert_eq!(
        fs::read(h.home.join("Downloads/old.iso")).unwrap().len(),
        2 << 20
    );
}

#[test]
fn only_build_folders_allow_a_delete_for_good() {
    let h = home("d");
    let (r, report) = run_for(&h);
    let id = r.db.lock().unwrap().create_plan("delete").unwrap();
    let nodes = [
        node(&report, "deep.artifact.node-modules"),
        node(&report, "deep.download"),
    ];
    let p = plan(&r.cat, &r.ctx, &report, &nodes, CleanMethod::Delete, id);
    let by = |rule: &str| p.ops.iter().find(|o| o.rule == rule).unwrap();
    assert!(by("deep.artifact.node-modules").denied.is_none());
    assert_eq!(
        by("deep.download").denied,
        Some(DenyReason::MethodNotAllowed)
    );
    let res = execute(&r.cat, &r.ctx, &r.db, &p, |_| {});
    assert!(!h.home.join("web/node_modules").exists());
    assert!(h.home.join("Downloads/old.iso").exists());
    assert_eq!(res.status, "PartiallyCompleted");
}

#[test]
fn a_change_after_the_scan_denies_the_item() {
    let h = home("c");
    let (r, report) = run_for(&h);
    let nodes = [
        node(&report, "deep.artifact.target"),
        node(&report, "deep.download"),
    ];
    // The project file goes away, and someone uses the download again.
    fs::remove_file(h.home.join("proj/Cargo.toml")).unwrap();
    age(&h.home.join("Downloads/old.iso"), 0);
    let id = r.db.lock().unwrap().create_plan("quarantine").unwrap();
    let p = plan(&r.cat, &r.ctx, &report, &nodes, CleanMethod::Quarantine, id);
    assert!(p.ops.iter().all(|o| o.denied.is_some()), "{:?}", p.ops);
    execute(&r.cat, &r.ctx, &r.db, &p, |_| {});
    assert!(h.home.join("proj/target").exists());
    assert!(h.home.join("Downloads/old.iso").exists());
}
