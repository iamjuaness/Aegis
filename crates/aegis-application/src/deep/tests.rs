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
    let found = detect(&t, &h.env, &Default::default(), now());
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
    assert_eq!(
        rules(&detect(&proj, &h.env, &Default::default(), now())).len(),
        1
    );
    let dl = tree(&[h.home.join("Downloads")]);
    assert_eq!(
        rules(&detect(&dl, &h.env, &Default::default(), now()))[0].0,
        "deep.download"
    );
    // Hidden folders stay out even as a scan root.
    assert!(detect(
        &tree(&[h.home.join(".hidden")]),
        &h.env,
        &Default::default(),
        now()
    )
    .is_empty());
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
    let found = detect(
        &tree(std::slice::from_ref(&h.home)),
        &h.env,
        &Default::default(),
        now(),
    );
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
        programs: Default::default(),
    };
    let report = analyze(
        &tree(std::slice::from_ref(&h.home)),
        &cat,
        &ctx.env,
        Vec::new(),
        &ctx.programs,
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
    let p = plan(
        &r.cat,
        &r.ctx,
        &report.findings,
        &nodes,
        CleanMethod::Quarantine,
        id,
    );
    assert!(p.ops.iter().all(|o| o.denied.is_none()), "{:?}", p.ops);
    let res = execute(&r.cat, &r.ctx, &r.db, &p, |_| {});
    assert_eq!(res.status, aegis_core::PlanStatus::Completed, "{res:?}");
    assert!(!h.home.join("proj/target").exists());
    assert!(!h.home.join("Downloads/old.iso").exists());
    assert!(h.home.join("proj/Cargo.toml").exists());

    for o in &res.ops {
        let back = restore(&r.ctx, &r.db, o.id, false).unwrap();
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
fn a_deep_item_can_be_deleted_for_good() {
    let h = home("d");
    let (r, report) = run_for(&h);
    let id = r.db.lock().unwrap().create_plan("delete").unwrap();
    let nodes = [
        node(&report, "deep.artifact.node-modules"),
        node(&report, "deep.download"),
    ];
    let p = plan(
        &r.cat,
        &r.ctx,
        &report.findings,
        &nodes,
        CleanMethod::Delete,
        id,
    );
    assert!(p.ops.iter().all(|o| o.denied.is_none()));
    let res = execute(&r.cat, &r.ctx, &r.db, &p, |_| {});
    assert!(!h.home.join("web/node_modules").exists());
    assert!(!h.home.join("Downloads/old.iso").exists());
    assert_eq!(res.status, aegis_core::PlanStatus::Completed);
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
    let p = plan(
        &r.cat,
        &r.ctx,
        &report.findings,
        &nodes,
        CleanMethod::Quarantine,
        id,
    );
    assert!(p.ops.iter().all(|o| o.denied.is_some()), "{:?}", p.ops);
    execute(&r.cat, &r.ctx, &r.db, &p, |_| {});
    assert!(h.home.join("proj/target").exists());
    assert!(h.home.join("Downloads/old.iso").exists());
}

/// AppData/{Local/Brave/User Data/Default, Roaming/Notes} with real caches, the user data next
/// to them, and folders that only look like a cache.
fn app_data(h: &Home) -> PathBuf {
    let big = APP_CACHE_MIN_BYTES as usize + 1;
    let local = h.home.join("AppData/Local");
    let profile = local.join("Brave/User Data/Default");
    write(&profile.join("Cache/Cache_Data/data_0"), big);
    write(&profile.join("Login Data"), big);
    write(&profile.join("Service Worker/ScriptCache/a"), 10);
    write(&profile.join("Service Worker/CacheStorage/a"), big);
    write(
        &local.join("Packages/1.Chat_x/LocalCache/Code Cache/js/a"),
        big,
    );
    write(&local.join("notes-updater/installer.exe"), big);
    write(&h.home.join("AppData/Roaming/Notes/GPUCache/data_0"), 10);
    // No marker: the name alone proves nothing.
    write(&local.join("Game/Cache/save.dat"), big);
    write(&local.join("Game/logs/diary.txt"), big);
    write(
        &local.join("Aegis/Quarantine/op-1/payload/Cache/Cache_Data/a"),
        big,
    );
    profile
}

#[test]
fn finds_application_caches_and_leaves_the_user_data() {
    let h = home("app");
    app_data(&h);
    let expected = [
        ("deep.app-cache.code", "Code Cache"),
        ("deep.app-cache.updater", "notes-updater"),
        ("deep.app-cache.web", "Cache"),
        ("deep.app-cache.web-storage", "CacheStorage"),
    ]
    .map(|(a, b)| (a.to_string(), b.to_string()));
    let only_apps = |root: PathBuf| {
        let mut f = detect(&tree(&[root]), &h.env, &Default::default(), now());
        f.retain(|f| f.rule.starts_with(APP_CACHE));
        f
    };
    let found = only_apps(h.home.clone());
    assert_eq!(rules(&found), expected);
    // The same result when the scan starts inside AppData.
    assert_eq!(rules(&only_apps(h.home.join("AppData"))), expected);
    let get = |r: &str| found.iter().find(|f| f.rule == r).unwrap();
    assert_eq!(get("deep.app-cache.web").name.en, "Brave: Web cache");
    assert_eq!(
        get("deep.app-cache.code").name.en,
        "1.Chat: Compiled script cache"
    );
    // A web page can keep its own data there: the user must select it.
    assert_eq!(get(WEB_STORAGE).safety, SafetyClass::Review);
    assert!(!get(WEB_STORAGE).recommended);
}

#[test]
fn an_application_cache_goes_and_the_profile_stays() {
    let h = home("appdel");
    let profile = app_data(&h);
    let (r, report) = run_for(&h);
    let id = r.db.lock().unwrap().create_plan("delete").unwrap();
    let nodes = [node(&report, "deep.app-cache.web")];
    let p = plan(
        &r.cat,
        &r.ctx,
        &report.findings,
        &nodes,
        CleanMethod::Delete,
        id,
    );
    assert_eq!(p.ops[0].denied, None);
    assert_eq!(
        execute(&r.cat, &r.ctx, &r.db, &p, |_| {}).status,
        aegis_core::PlanStatus::Completed
    );
    assert!(!profile.join("Cache").exists());
    assert!(profile.join("Login Data").exists());
}

#[test]
fn an_application_cache_is_checked_again_on_disk() {
    let h = home("appchk");
    let profile = app_data(&h);
    let go = |p: &Path, rule: &str| check(&h.env, p, rule, VERSION, now());
    let web = "deep.app-cache.web";
    assert_eq!(go(&profile.join("Cache"), web), Ok(()));
    // Another folder name, no marker, or a place outside AppData.
    assert_eq!(go(&profile, web), Err(DenyReason::RuleChanged));
    let game = h.home.join("AppData/Local/Game/Cache");
    assert_eq!(go(&game, web), Err(DenyReason::RuleChanged));
    write(&h.home.join("Documents/Cache/Cache_Data/a"), 10);
    let docs = h.home.join("Documents/Cache");
    assert_eq!(go(&docs, web), Err(DenyReason::RuleChanged));
}

/// Chromium keeps `lockfile` open without sharing while it runs.
#[cfg(windows)]
#[test]
fn a_running_application_keeps_its_cache() {
    use std::os::windows::fs::OpenOptionsExt;
    let h = home("applock");
    let profile = app_data(&h);
    let lock = profile.parent().unwrap().join("lockfile");
    let go = || {
        check(
            &h.env,
            &profile.join("Cache"),
            "deep.app-cache.web",
            VERSION,
            now(),
        )
    };
    let held = fs::File::options()
        .write(true)
        .create(true)
        .truncate(true)
        .share_mode(0)
        .open(&lock)
        .unwrap();
    assert_eq!(go(), Err(DenyReason::AppRunning));
    drop(held);
    assert_eq!(go(), Ok(()));
}

#[test]
fn a_build_folder_belongs_to_its_repository() {
    let h = home("project");
    // One repository with two packages, and a repository of the home folder itself.
    for f in ["mono/.git/HEAD", ".git/HEAD", "mono/Cargo.toml"] {
        write(&h.home.join(f), 10);
    }
    write(&h.home.join("mono/target/debug/x.bin"), 5000);
    write(&h.home.join("mono/apps/web/package.json"), 10);
    write(&h.home.join("mono/apps/web/node_modules/m/i.js"), 3000);
    let t = tree(std::slice::from_ref(&h.home));
    let mut got: Vec<_> = detect(&t, &h.env, &Default::default(), now())
        .into_iter()
        .map(|f| {
            let rel = |p: &Path| {
                let r = p.strip_prefix(&h.home).unwrap();
                r.to_string_lossy().replace('\\', "/")
            };
            (rel(&f.path), f.project.as_deref().map(rel))
        })
        .collect();
    got.sort();
    let want = [
        ("Downloads/old.iso", None),
        ("mono/apps/web/node_modules", Some("mono")),
        ("mono/target", Some("mono")),
        ("proj/target", Some("proj")),
        ("web/node_modules", Some("web")),
    ];
    assert_eq!(
        got,
        want.map(|(a, b)| (a.to_string(), b.map(str::to_string)))
    );
}
