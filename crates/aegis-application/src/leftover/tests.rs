use super::*;
use crate::cleanup::{execute, plan, restore, CleanMethod, Context};
use aegis_analyzer::TreeBuilder;
use aegis_providers::apps::Program;
use aegis_rules::{Catalog, Os};
use aegis_storage::Storage;
use std::{
    fs,
    path::PathBuf,
    sync::{atomic::AtomicBool, Mutex},
    time::{Duration, SystemTime},
};

struct Home {
    home: PathBuf,
    local: PathBuf,
    env: Env,
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.home);
    }
}

fn write(p: &Path) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, vec![7u8; MIN_BYTES as usize]).unwrap();
}

/// Sets the time of all the entries below `p`, the contents first.
fn age(p: &Path, days: u64) {
    for e in fs::read_dir(p).into_iter().flatten().flatten() {
        age(&e.path(), days);
    }
    let mut o = fs::File::options();
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // Without this flag, Windows does not open a folder.
        o.write(true).custom_flags(0x0200_0000);
    }
    #[cfg(unix)]
    o.read(true);
    o.open(p)
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(days * DAY))
        .unwrap();
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

fn programs() -> Programs {
    let mut p = Programs::default();
    p.push(Program {
        name: "Paint Studio 4.1".into(),
        publisher: "Good Maker".into(),
        ..Default::default()
    });
    p
}

const GONE: &str = "Avasti Antivirus";
/// Folders that must stay, each one for a different reason.
const STAY: &[&str] = &[
    // An installed program and its publisher.
    "Paint Studio/cfg/a.bin",
    "Good Maker/cfg/a.bin",
    // The folder has another name, but it holds the folder of an installed program.
    "Umbrella/Paint Studio/a.bin",
    // Windows, Aegis, an identifier.
    "Packages/x/a.bin",
    "Aegis/Quarantine/a.bin",
    "Microsoft Things/a.bin",
    "{1A337638-27DA}/a.bin",
    // A program without an installer, saved games, a wallet, a document.
    "Portable Thing/bin/run.exe",
    "Old Quest/SaveGames/slot1.bin",
    "Star Quest/User/mf_save.hg",
    "Coinbox/wallet.dat",
    "Writer Pro/letters/one.docx",
];

fn home(name: &str) -> Home {
    let raw = std::env::temp_dir().join(format!("aegis-left-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&raw);
    fs::create_dir_all(&raw).unwrap();
    let home = fs::canonicalize(&raw).unwrap();
    let local = home.join("AppData").join("Local");
    write(&local.join(GONE).join("logs/a.bin"));
    for s in STAY {
        write(&local.join(s));
    }
    age(&local, 200);
    // One file in use is enough to keep a folder.
    write(&local.join("Fresh Program/old.bin"));
    age(&local.join("Fresh Program"), 200);
    write(&local.join("Fresh Program/new.bin"));
    let env = Env {
        os: Os::current(),
        dirs: [
            ("home".to_string(), home.clone()),
            ("local_app_data".to_string(), local.clone()),
        ]
        .into(),
    };
    Home { home, local, env }
}

fn tree(root: &Path) -> Tree {
    let mut b = TreeBuilder::default();
    aegis_scanner::scan(
        &[root.to_path_buf()],
        &Default::default(),
        &AtomicBool::new(false),
        |batch| batch.iter().for_each(|e| b.push(e)),
        |_| {},
    )
    .unwrap();
    b.finish()
}

#[test]
fn the_lists_are_in_order() {
    assert!([KEEP, PERSONAL_DIRS, PERSONAL_EXTS, PROGRAM_EXTS]
        .iter()
        .all(|l| l.windows(2).all(|w| w[0] < w[1])));
}

#[test]
fn finds_only_the_data_of_the_removed_program() {
    let h = home("find");
    let t = tree(&h.home);
    let found = detect(&t, &h.env, &programs(), &HashSet::new(), now());
    let names: Vec<_> = found
        .iter()
        .map(|f| f.path.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, [GONE]);
    assert_eq!(found[0].safety, SafetyClass::Review);
    assert_eq!(found[0].method, Method::Quarantine);
    assert!(!found[0].recommended);
    // Without an inventory, and for a folder of the catalog, there is no finding.
    let none = Programs::default();
    assert!(detect(&t, &h.env, &none, &HashSet::new(), now()).is_empty());
    let skip = HashSet::from([found[0].node]);
    assert!(detect(&t, &h.env, &programs(), &skip, now()).is_empty());
}

#[test]
fn the_check_on_disk_gives_the_same_answer() {
    let h = home("check");
    let go = |p: &Path| check(&h.env, &programs(), p, VERSION, now());
    assert_eq!(go(&h.local.join(GONE)), Ok(()));
    for s in STAY.iter().chain(&["Fresh Program/new.bin"]) {
        let dir = h.local.join(s.split('/').next().unwrap());
        assert!(go(&dir).is_err(), "{s}");
    }
    // A folder that is not directly in AppData/Local, and an old rule.
    assert!(go(&h.local.join(GONE).join("logs")).is_err());
    assert!(check(&h.env, &programs(), &h.local.join(GONE), VERSION + 1, now()).is_err());
}

fn context(h: &Home) -> Context {
    let aegis = h.home.join(".aegis");
    fs::create_dir_all(aegis.join("Quarantine")).unwrap();
    Context {
        quarantine: fs::canonicalize(aegis.join("Quarantine")).unwrap(),
        keep: vec![aegis],
        roots: vec![h.home.clone()],
        env: h.env.clone(),
        apps: Vec::new(),
        programs: programs(),
    }
}

#[test]
fn it_goes_to_quarantine_only_and_comes_back() {
    let h = home("clean");
    let mut ctx = context(&h);
    let cat = Catalog::parse(1, &[]).unwrap();
    let report =
        crate::intelligence::analyze(&tree(&h.home), &cat, &ctx.env, Vec::new(), &ctx.programs);
    let node = report
        .findings
        .iter()
        .find(|f| f.rule == RULE)
        .unwrap()
        .node;
    let db = Mutex::new(Storage::open_in_memory().unwrap());
    let id = || db.lock().unwrap().create_plan("quarantine").unwrap();
    let target = h.local.join(GONE);

    let p = plan(
        &cat,
        &ctx,
        &report.findings,
        &[node],
        CleanMethod::Delete,
        id(),
    );
    assert_eq!(
        (p.ops[0].denied, p.ops[0].method),
        (None, CleanMethod::Quarantine),
        "never a deletion"
    );

    let p = plan(
        &cat,
        &ctx,
        &report.findings,
        &[node],
        CleanMethod::Quarantine,
        id(),
    );
    assert_eq!(p.ops[0].denied, None);
    // The user installs the program again after the plan: nothing moves.
    ctx.programs.add(GONE);
    assert_eq!(
        execute(&cat, &ctx, &db, &p, |_| {}).ops[0].reason,
        Some(DenyReason::RuleChanged)
    );
    assert!(target.exists());

    ctx.programs = programs();
    let p = plan(
        &cat,
        &ctx,
        &report.findings,
        &[node],
        CleanMethod::Quarantine,
        id(),
    );
    let done = execute(&cat, &ctx, &db, &p, |_| {});
    assert!(!target.exists());
    restore(&ctx, &db, done.ops[0].id, false).unwrap();
    assert!(target.join("logs/a.bin").exists());
}

/// `apps`: the user moves the data of a program that is still here.
#[test]
fn the_data_of_an_installed_program_goes_to_quarantine_and_comes_back() {
    let h = home("data");
    let ctx = context(&h);
    let cat = Catalog::parse(1, &[]).unwrap();
    let t = tree(&h.home);
    let target = h.local.join("Paint Studio");
    // Not the folder of the publisher, of nobody, or a part of the data.
    let nodes: Vec<_> = ["Paint Studio", "Good Maker", GONE, "Paint Studio/cfg"]
        .iter()
        .map(|p| find(&t, &h.env, &h.local.join(p)).unwrap())
        .collect();
    let found = crate::apps::findings(&t, &h.env, &ctx.programs, &nodes);
    assert_eq!(found.iter().map(|f| f.node).collect::<Vec<_>>(), nodes[..1]);
    let db = Mutex::new(Storage::open_in_memory().unwrap());
    let id = db.lock().unwrap().create_plan("quarantine").unwrap();
    let p = plan(&cat, &ctx, &found, &nodes, CleanMethod::Delete, id);
    assert_eq!(
        (p.ops[0].denied, p.ops[0].method),
        (None, CleanMethod::Quarantine),
        "never a deletion"
    );
    let done = execute(&cat, &ctx, &db, &p, |_| {});
    assert!(!target.exists());
    restore(&ctx, &db, done.ops[0].id, false).unwrap();
    assert!(target.join("cfg/a.bin").exists());
}

#[test]
fn the_check_of_program_data_refuses_what_is_not_safe() {
    let h = home("data-check");
    let target = h.local.join("Paint Studio");
    let go = |programs: &Programs, open: &[&str], p: &Path| {
        let open = open.iter().map(|s| s.to_string()).collect();
        crate::apps::check(&h.env, programs, &open, p, crate::apps::VERSION)
    };
    let here = programs();
    assert_eq!(go(&here, &["other.exe"], &target), Ok(()));
    assert_eq!(
        go(&here, &["paint studio.exe"], &target),
        Err(DenyReason::AppRunning)
    );
    // Another folder, Windows, Aegis, a store package, no owner.
    for p in ["Good Maker", "Microsoft", "Aegis", "Packages/x", GONE] {
        let p = h.local.join(p);
        assert_eq!(go(&here, &[], &p), Err(DenyReason::RuleChanged), "{p:?}");
    }
    // Another program, or an uninstaller, lives in the folder.
    let mut lives = programs();
    lives.push(Program {
        name: "Plugin".into(),
        path: Some(target.join("plugin")),
        ..Default::default()
    });
    assert_eq!(go(&lives, &[], &target), Err(DenyReason::RuleChanged));
    write(&target.join("Run.EXE"));
    assert_eq!(go(&here, &[], &target), Err(DenyReason::NotCleanable));
}
