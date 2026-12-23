use super::*;
use crate::intelligence::analyze;
use aegis_analyzer::TreeBuilder;
use aegis_rules::Os;
use std::{collections::HashSet, fs, sync::atomic::AtomicBool};

const CATALOG: &str = r#"
[[app]]
id = "tool"
name = "Tool"
os = "OS"
paths = ["{home}/tool.bin"]
processes = ["tool.exe"]

[[app]]
id = "gone"
name = "Gone"
os = "OS"
paths = ["{home}/gone.bin"]

[[rule]]
id = "c.cache"
version = 2
provider = "test"
os = "OS"
kind = "cache"
safety = "Safe"
risk = "low"
method = "direct_delete"
confidence = 95
app = "tool"
close_app = true
name = { en = "C cache", es = "C" }
reason = { en = "a", es = "a" }
locations = ["{home}/c/*/Cache"]
examples = ["{home}/c/p/Cache"]

[[rule]]
id = "q.cache"
version = 1
provider = "test"
os = "OS"
kind = "temporary"
safety = "Conditional"
risk = "low"
method = "quarantine"
confidence = 90
name = { en = "Q", es = "Q" }
reason = { en = "a", es = "a" }
locations = ["{home}/q"]
examples = ["{home}/q"]

[[rule]]
id = "sys"
version = 1
provider = "test"
os = "OS"
kind = "protected"
safety = "Protected"
risk = "high"
method = "none"
confidence = 100
name = { en = "S", es = "S" }
reason = { en = "a", es = "a" }
locations = ["{home}/sys"]
examples = ["{home}/sys"]

[[rule]]
id = "old"
version = 1
provider = "test"
os = "OS"
kind = "residual"
safety = "Review"
risk = "medium"
method = "quarantine"
confidence = 60
app = "gone"
when = "uninstalled"
name = { en = "O", es = "O" }
reason = { en = "a", es = "a" }
locations = ["{home}/old"]
examples = ["{home}/old"]

[[rule]]
id = "t.cache"
version = 1
provider = "test"
os = "OS"
kind = "cache"
safety = "Safe"
risk = "low"
method = "quarantine"
confidence = 90
command = ["cargo", "--version"]
name = { en = "T", es = "T" }
reason = { en = "a", es = "a" }
locations = ["{home}/t"]
examples = ["{home}/t"]

[[rule]]
id = "m.cache"
version = 1
provider = "test"
os = "OS"
kind = "cache"
safety = "Safe"
risk = "low"
method = "quarantine"
confidence = 90
command = ["aegis-no-such-tool", "clean"]
name = { en = "T", es = "T" }
reason = { en = "a", es = "a" }
locations = ["{home}/m"]
examples = ["{home}/m"]

[[rule]]
id = "f.cache"
version = 1
provider = "test"
os = "OS"
kind = "cache"
safety = "Safe"
risk = "low"
method = "quarantine"
confidence = 90
command = ["cargo", "--no-such-flag"]
name = { en = "T", es = "T" }
reason = { en = "a", es = "a" }
locations = ["{home}/f"]
examples = ["{home}/f"]
"#;

struct Setup {
    home: PathBuf,
    cat: Catalog,
    ctx: Context,
    report: crate::intelligence::Report,
    db: Mutex<Storage>,
}

impl Drop for Setup {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.home);
    }
}

fn write(p: &Path, n: usize) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, vec![7u8; n]).unwrap();
}

/// home/: c/p/Cache/{a,sub/b}, q/t.tmp, sys/s.dll, old/o.dat, personal/thesis.docx
fn setup(name: &str) -> Setup {
    let raw = std::env::temp_dir().join(format!("aegis-cu-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&raw);
    fs::create_dir_all(&raw).unwrap();
    let home = fs::canonicalize(&raw).unwrap();
    write(&home.join("c/p/Cache/a.bin"), 1000);
    write(&home.join("c/p/Cache/sub/b.bin"), 2000);
    write(&home.join("q/t.tmp"), 500);
    write(&home.join("sys/s.dll"), 100);
    write(&home.join("old/o.dat"), 100);
    write(&home.join("personal/thesis.docx"), 10);
    write(&home.join("tool.bin"), 1);
    write(&home.join("t/x.bin"), 300);
    write(&home.join("m/y.bin"), 300);
    write(&home.join("f/z.bin"), 300);
    let os = if cfg!(windows) { "windows" } else { "linux" };
    let cat = Catalog::parse(
        1,
        &[("t.toml", &CATALOG.replace("\"OS\"", &format!("\"{os}\"")))],
    )
    .unwrap();
    let env = Env {
        os: Os::current(),
        dirs: [("home".to_string(), home.clone())].into(),
    };
    let apps = detect_apps(&cat, &env, |p| p.exists(), &HashSet::new());
    let aegis = home.join(".aegis");
    fs::create_dir_all(aegis.join("Quarantine")).unwrap();
    let ctx = Context {
        quarantine: fs::canonicalize(aegis.join("Quarantine")).unwrap(),
        keep: vec![aegis],
        roots: vec![home.clone()],
        env,
        apps,
        programs: Default::default(),
    };
    let mut b = TreeBuilder::default();
    aegis_scanner::scan(
        std::slice::from_ref(&home),
        &Default::default(),
        &AtomicBool::new(false),
        |batch| batch.iter().for_each(|e| b.push(e)),
        |_| {},
    )
    .unwrap();
    let report = analyze(&b.finish(), &cat, &ctx.env, ctx.apps.clone(), &ctx.programs);
    Setup {
        home,
        cat,
        ctx,
        report,
        db: Mutex::new(Storage::open_in_memory().unwrap()),
    }
}

impl Setup {
    fn node(&self, rule: &str) -> u32 {
        self.report
            .findings
            .iter()
            .find(|f| f.rule == rule)
            .unwrap()
            .node
    }
    fn plan(&self, rules: &[&str], method: CleanMethod) -> Plan {
        let nodes: Vec<u32> = rules.iter().map(|r| self.node(r)).collect();
        let id = self
            .db
            .lock()
            .unwrap()
            .create_plan(method.as_str())
            .unwrap();
        plan(
            &self.cat,
            &self.ctx,
            &self.report.findings,
            &nodes,
            method,
            id,
        )
    }
    fn run(&self, p: &Plan) -> PlanResult {
        execute(&self.cat, &self.ctx, &self.db, p, |_| {})
    }
    fn files(&self, rel: &str) -> usize {
        fs::read_dir(self.home.join(rel)).unwrap().count()
    }
}

#[test]
fn quarantine_moves_and_restore_brings_back() {
    let s = setup("qr");
    let p = s.plan(&["c.cache", "q.cache"], CleanMethod::Quarantine);
    assert!(p.ops.iter().all(|o| o.denied.is_none()), "{:?}", p.ops);
    assert_eq!(p.ops.iter().map(|o| o.size.files).sum::<u64>(), 3);
    // The simulation changes nothing.
    assert_eq!(s.files("c/p/Cache"), 2);

    let r = s.run(&p);
    assert_eq!(r.status, PlanStatus::Completed);
    assert_eq!((r.files, r.failed), (3, 0));
    assert_eq!(s.files("c/p/Cache"), 0);
    assert!(s.home.join("c/p/Cache").is_dir(), "the folder itself stays");
    let log = s.db.lock().unwrap().operations(10).unwrap();
    assert!(log
        .iter()
        .all(|o| o.status == OpStatus::Completed && o.quarantine.is_some()));

    let op = r.ops.iter().find(|o| o.rule == "c.cache").unwrap();
    let back = restore(&s.ctx, &s.db, op.id, false).unwrap();
    assert_eq!((back.files, back.failed), (2, 0));
    assert_eq!(
        fs::read(s.home.join("c/p/Cache/sub/b.bin")).unwrap().len(),
        2000
    );
    let row = s.db.lock().unwrap().operation(op.id).unwrap().unwrap();
    assert_eq!(row.status, OpStatus::Restored);
    assert!(restore(&s.ctx, &s.db, op.id, false).is_err(), "only once");
}

#[test]
fn protected_findings_are_rejected_and_review_ones_only_go_to_quarantine() {
    let s = setup("deny");
    // Data of a removed application: never a delete, but the user can quarantine it.
    let p = s.plan(&["old"], CleanMethod::Quarantine);
    assert_eq!(p.ops[0].denied, None);
    let p = s.plan(&["sys", "old"], CleanMethod::Delete);
    let op = |r: &str| p.ops.iter().find(|o| o.rule == r).unwrap();
    assert_eq!(op("sys").denied, Some(DenyReason::Protected));
    assert_eq!(
        (op("old").denied, op("old").method),
        (None, CleanMethod::Quarantine)
    );
    let r = s.run(&p);
    assert_eq!(r.status, PlanStatus::PartiallyCompleted);
    assert_eq!((s.files("sys"), s.files("old")), (1, 0));
    let old = r.ops.iter().find(|o| o.rule == "old").unwrap();
    assert!(old.quarantine.is_some());
    restore(&s.ctx, &s.db, old.id, false).unwrap();
    assert_eq!(s.files("old"), 1);
    // Rejections are in the log too.
    let log = s.db.lock().unwrap().operations(10).unwrap();
    assert_eq!(
        log.iter()
            .filter(|o| o.status == OpStatus::Rejected)
            .count(),
        1
    );
}

#[test]
fn a_delete_plan_moves_the_rest_to_quarantine() {
    let s = setup("del");
    let p = s.plan(&["c.cache", "q.cache"], CleanMethod::Delete);
    let q = p.ops.iter().find(|o| o.rule == "q.cache").unwrap();
    assert_eq!((q.denied, q.method), (None, CleanMethod::Quarantine));
    let r = s.run(&p);
    assert_eq!(r.status, PlanStatus::Completed);
    assert_eq!((s.files("c/p/Cache"), s.files("q")), (0, 0));
    for o in &r.ops {
        assert_eq!(o.quarantine.is_some(), o.rule == "q.cache", "{}", o.rule);
    }
    let log = s.db.lock().unwrap().operations(10).unwrap();
    let method = |r: &str| log.iter().find(|o| o.rule == r).unwrap().method.clone();
    assert_eq!(
        (method("c.cache"), method("q.cache")),
        ("delete".into(), "quarantine".into())
    );
}

#[test]
fn a_running_app_blocks_its_cache() {
    let mut s = setup("run");
    for a in &mut s.ctx.apps {
        a.running = a.id == "tool";
    }
    let p = s.plan(&["c.cache"], CleanMethod::Quarantine);
    assert_eq!(p.ops[0].denied, Some(DenyReason::AppRunning));
}

#[test]
fn a_changed_folder_is_rejected_before_the_operation() {
    let s = setup("ident");
    let p = s.plan(&["c.cache"], CleanMethod::Quarantine);
    assert_eq!(p.ops[0].denied, None);
    // After the preview, another folder takes the same path.
    // The old folder stays on disk, so the new folder cannot get its inode number again.
    let c = s.home.join("c/p/Cache");
    fs::rename(&c, s.home.join("c/p/Old")).unwrap();
    write(&c.join("new.bin"), 10);
    let r = s.run(&p);
    assert_eq!(r.ops[0].reason, Some(DenyReason::IdentityChanged));
    assert_eq!(s.files("c/p/Cache"), 1);
}

#[test]
fn a_link_in_place_of_the_folder_is_rejected() {
    let s = setup("link");
    let p = s.plan(&["c.cache"], CleanMethod::Delete);
    let c = s.home.join("c/p/Cache");
    fs::remove_dir_all(&c).unwrap();
    let personal = s.home.join("personal");
    #[cfg(unix)]
    let made = std::os::unix::fs::symlink(&personal, &c).is_ok();
    #[cfg(windows)]
    let made = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(&c)
        .arg(&personal)
        .output()
        .is_ok_and(|o| o.status.success());
    if !made {
        eprintln!("skip: cannot create a directory link");
        return;
    }
    let r = s.run(&p);
    assert_eq!(r.ops[0].reason, Some(DenyReason::LinkInPath));
    assert!(personal.join("thesis.docx").exists());
    // A path through the link is rejected too.
    let through = c.join("x");
    fs::create_dir_all(&through).unwrap();
    let v = validate(
        &s.cat,
        &s.ctx,
        &through,
        "c.cache",
        2,
        None,
        CleanMethod::Delete,
    );
    assert!(v.is_err());
}

#[test]
fn an_interrupted_quarantine_is_recovered_and_restorable() {
    let s = setup("crash");
    let target = s.home.join("q");
    let id = {
        let db = s.db.lock().unwrap();
        let plan = db.create_plan("quarantine").unwrap();
        db.start_operation(
            plan,
            "q.cache",
            1,
            &target.to_string_lossy(),
            "quarantine",
            "user",
        )
        .unwrap()
    };
    // The process stopped after the first move.
    let dir = s.ctx.quarantine.join(format!("op-{id}"));
    let m = Manifest {
        version: 1,
        operation: id,
        origin: target.clone(),
        rule: "q.cache".into(),
        rule_version: 1,
        reason: "Q".into(),
        created: 0,
    };
    aegis_cleaner::quarantine_contents(&target, None, &dir, &m).unwrap();
    s.db.lock()
        .unwrap()
        .set_quarantine(id, &dir.to_string_lossy())
        .unwrap();

    assert_eq!(recover(&s.db), 1);
    let row = s.db.lock().unwrap().operation(id).unwrap().unwrap();
    assert_eq!((row.status, row.files), (OpStatus::Interrupted, 1));
    restore(&s.ctx, &s.db, id, false).unwrap();
    assert_eq!(s.files("q"), 1);
}

#[test]
fn a_changed_manifest_blocks_restore() {
    let s = setup("tamper");
    let r = s.run(&s.plan(&["q.cache"], CleanMethod::Quarantine));
    let op = &r.ops[0];
    let dir = op.quarantine.clone().unwrap();
    let mut m = aegis_cleaner::read_manifest(&dir).unwrap();
    m.origin = s.home.join("personal");
    fs::write(
        dir.join(aegis_cleaner::MANIFEST),
        serde_json::to_vec(&m).unwrap(),
    )
    .unwrap();
    assert!(restore(&s.ctx, &s.db, op.id, false).is_err());
    // Purge still works: it only deletes inside the quarantine.
    purge(&s.ctx, &s.db, op.id, "user", &Default::default()).unwrap();
    assert!(!dir.exists());
    assert!(s.home.join("personal/thesis.docx").exists());
}

#[test]
fn a_rule_command_runs_when_its_tool_is_here() {
    let s = setup("cmd");
    let p = s.plan(&["t.cache", "m.cache", "f.cache"], CleanMethod::Quarantine);
    let op = |r: &str| p.ops.iter().find(|o| o.rule == r).unwrap();
    assert_eq!(op("t.cache").method, CleanMethod::Command);
    assert_eq!(op("t.cache").command, ["cargo", "--version"]);
    // No tool on this machine: the plan method applies.
    assert_eq!(op("m.cache").method, CleanMethod::Quarantine);
    assert!(op("m.cache").command.is_empty());
    assert!(p.ops.iter().all(|o| o.denied.is_none()), "{:?}", p.ops);

    let r = s.run(&p);
    let res = |rule: &str| r.ops.iter().find(|o| o.rule == rule).unwrap();
    // The tool decides what it removes: `cargo --version` removes nothing.
    assert_eq!(res("t.cache").status, OpStatus::Completed);
    assert_eq!(res("t.cache").outcome.files, 0);
    assert_eq!(s.files("t"), 1);
    assert_eq!(res("m.cache").status, OpStatus::Completed);
    assert_eq!(s.files("m"), 0);
    // A tool that fails gives a failed operation with its output.
    assert_eq!(res("f.cache").status, OpStatus::Failed);
    assert!(res("f.cache")
        .error
        .as_deref()
        .unwrap()
        .contains("cargo --no-such-flag"));
    assert_eq!(s.files("f"), 1);
    let log = s.db.lock().unwrap().operations(10).unwrap();
    assert!(log
        .iter()
        .any(|o| o.method == "command" && o.status == OpStatus::Completed));
}

#[test]
fn the_command_method_needs_a_rule_command() {
    let s = setup("cmd-deny");
    let p = s.plan(&["q.cache"], CleanMethod::Command);
    assert_eq!(p.ops[0].denied, Some(DenyReason::MethodNotAllowed));
}

#[test]
fn a_schedule_runs_only_the_enabled_undoable_rules() {
    let s = setup("sched");
    // t.cache has a tool command, q.cache is not enabled, sys is protected, old is Review.
    let rules: Vec<String> = ["c.cache", "t.cache", "sys", "old"]
        .map(String::from)
        .into();
    let p = crate::schedule::prepare(&s.cat, &s.ctx, &s.report, &rules, &s.db)
        .unwrap()
        .unwrap();
    let names: Vec<_> = p.ops.iter().map(|o| o.rule.as_str()).collect();
    assert_eq!(names, ["c.cache"]);
    assert_eq!(p.method, CleanMethod::Quarantine);

    let r = s.run(&p);
    assert_eq!((r.status, r.files), (PlanStatus::Completed, 2));
    assert_eq!(s.files("c/p/Cache"), 0);
    // Nothing else changed.
    assert_eq!(s.files("q"), 1);
    assert_eq!(s.files("t"), 1);
    assert_eq!(s.files("personal"), 1);
    let op = r.ops.iter().find(|o| o.rule == "c.cache").unwrap();
    assert!(op.quarantine.is_some(), "a scheduled run is undoable");
    assert!(restore(&s.ctx, &s.db, op.id, false).is_ok());

    // No enabled rule with something to clean: no plan.
    let none = crate::schedule::prepare(&s.cat, &s.ctx, &s.report, &["sys".into()], &s.db).unwrap();
    assert!(none.is_none());
}

#[test]
fn a_changed_quarantine_needs_the_consent_of_the_user() {
    let s = setup("seal");
    let r = s.run(&s.plan(&["q.cache"], CleanMethod::Quarantine));
    let op = &r.ops[0];
    let held = op.quarantine.clone().unwrap().join("payload/extra.exe");
    fs::write(&held, b"not from Aegis").unwrap();
    let e = restore(&s.ctx, &s.db, op.id, false).unwrap_err();
    assert!(matches!(e, AppError::QuarantineChanged));
    assert_eq!(s.files("q"), 0, "nothing moves before the consent");
    assert_eq!(restore(&s.ctx, &s.db, op.id, true).unwrap().files, 2);
}

#[test]
fn shared_space_is_not_in_the_plan_nor_in_the_result() {
    let mut s = setup("shared");
    let all = s.plan(&["q.cache"], CleanMethod::Quarantine).ops[0].frees;
    for f in &mut s.report.findings {
        f.reclaimable -= f.reclaimable.min(4096);
    }
    let p = s.plan(&["q.cache"], CleanMethod::Quarantine);
    assert_eq!(p.ops[0].size.allocated, all);
    assert_eq!(p.ops[0].frees, all - 4096);
    assert_eq!(s.run(&p).bytes, all - 4096);
}

/// Environment of the child process in the tests that kill Aegis in the middle of its work.
const CHILD: &str = "AEGIS_KILL_TEST";

/// Not a test by itself: the victim. It moves or deletes until the parent kills it.
#[test]
#[ignore = "started by the kill tests"]
fn kill_test_child() {
    let Some(arg) = std::env::var_os(CHILD) else {
        return;
    };
    let root = PathBuf::from(arg);
    let (from, op) = (root.join("cache"), root.join("q/op-1"));
    if root.join("purge").exists() {
        aegis_cleaner::purge(&op, &Default::default()).unwrap();
    } else {
        let m = Manifest {
            version: 1,
            operation: 1,
            origin: from.clone(),
            rule: "q.cache".into(),
            rule_version: 1,
            reason: "Q".into(),
            created: 0,
        };
        aegis_cleaner::quarantine_contents(&from, None, &op, &m).unwrap();
    }
}

/// Starts the child and kills it as soon as `now` is true, like a crash or a power loss.
/// True when the child was still in the middle of its work.
fn kill_when(root: &Path, now: impl Fn() -> bool) -> bool {
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", "cleanup::tests::kill_test_child"])
        .env(CHILD, root)
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    loop {
        if child.try_wait().unwrap().is_some() {
            return false;
        }
        if now() {
            child.kill().unwrap();
            return !child.wait().unwrap().success();
        }
    }
}

fn names(dir: &Path) -> HashSet<String> {
    let list = fs::read_dir(dir).into_iter().flatten().flatten();
    list.map(|e| e.file_name().to_string_lossy().into_owned())
        .collect()
}

/// A real kill in the middle of a quarantine and in the middle of a purge. No file can be lost
/// or be in two places, and the next start brings the log and the disk together again.
#[test]
fn a_killed_process_loses_nothing() {
    const N: usize = 3000;
    let s = setup("kill");
    let root = s.home.join("kill");
    let (from, q) = (root.join("cache"), root.join("q"));
    let held = q.join("op-1/payload");
    fs::create_dir_all(&from).unwrap();
    fs::create_dir_all(&q).unwrap();
    for i in 0..N {
        fs::write(from.join(i.to_string()), i.to_string()).unwrap();
    }
    let ctx = Context {
        quarantine: q.clone(),
        ..Context {
            env: s.ctx.env.clone(),
            apps: s.ctx.apps.clone(),
            roots: s.ctx.roots.clone(),
            quarantine: PathBuf::new(),
            keep: Vec::new(),
            programs: Default::default(),
        }
    };
    let id = {
        let db = s.db.lock().unwrap();
        let plan = db.create_plan("quarantine").unwrap();
        let t = from.to_string_lossy();
        let id = db
            .start_operation(plan, "q.cache", 1, &t, "quarantine", "user")
            .unwrap();
        db.set_quarantine(id, &q.join("op-1").to_string_lossy())
            .unwrap();
        id
    };
    assert_eq!(id, 1);

    let cut = kill_when(&root, || names(&held).len() > 20);
    assert!(cut, "the child ended before the kill: make N larger");
    let (left, moved) = (names(&from), names(&held));
    assert!(!left.is_empty() && !moved.is_empty());
    assert!(left.is_disjoint(&moved), "a file is in one place only");
    assert_eq!(left.len() + moved.len(), N, "no file is lost");

    // The next start: the quarantine can be restored, and everything is back.
    assert_eq!(recover(&s.db), 1);
    let back = restore(&ctx, &s.db, id, false).unwrap();
    assert_eq!((back.files as usize, back.failed), (moved.len(), 0));
    for i in 0..N {
        let text = fs::read_to_string(from.join(i.to_string())).unwrap();
        assert_eq!(text, i.to_string());
    }

    // Now a purge that is killed. The files of another folder must not change.
    let id = {
        let db = s.db.lock().unwrap();
        let plan = db.create_plan("quarantine").unwrap();
        let t = from.to_string_lossy();
        let id = db
            .start_operation(plan, "q.cache", 1, &t, "quarantine", "user")
            .unwrap();
        db.set_quarantine(id, &q.join("op-1").to_string_lossy())
            .unwrap();
        id
    };
    let m = Manifest {
        version: 1,
        operation: id,
        origin: from.clone(),
        rule: "q.cache".into(),
        rule_version: 1,
        reason: "Q".into(),
        created: 0,
    };
    aegis_cleaner::quarantine_contents(&from, None, &q.join("op-1"), &m).unwrap();
    recover(&s.db);
    s.db.lock()
        .unwrap()
        .set_phase(id, Some(Phase::Purging))
        .unwrap();
    fs::write(root.join("purge"), b"").unwrap();
    let cut = kill_when(&root, || names(&held).len() < N - 20);
    assert!(cut, "the child ended before the kill: make N larger");
    assert!(!names(&held).is_empty());
    assert!(
        restore(&ctx, &s.db, id, true).is_err(),
        "a purge that started is not restorable"
    );
    assert_eq!(resume(&ctx, &s.db), 1);
    assert!(!q.join("op-1").exists());
    let row = s.db.lock().unwrap().operation(id).unwrap().unwrap();
    assert!(row.purged_at.is_some() && row.phase.is_none());
    assert_eq!(resume(&ctx, &s.db), 0);
    assert!(s.home.join("personal/thesis.docx").exists());
}

#[test]
fn a_restore_that_was_cut_is_offered_again() {
    let s = setup("cut-restore");
    let r = s.run(&s.plan(&["c.cache", "q.cache"], CleanMethod::Quarantine));
    let op = |rule: &str| r.ops.iter().find(|o| o.rule == rule).unwrap();
    let (c, q) = (op("c.cache"), op("q.cache"));
    let phase = |id| {
        s.db.lock()
            .unwrap()
            .set_phase(id, Some(Phase::Restoring))
            .unwrap()
    };
    // Cut after the first item.
    phase(c.id);
    let held = c.quarantine.clone().unwrap().join("payload/a.bin");
    fs::rename(held, s.home.join("c/p/Cache/a.bin")).unwrap();
    // Cut after the last item, before the log.
    phase(q.id);
    aegis_cleaner::restore(q.quarantine.as_ref().unwrap(), &s.home.join("q")).unwrap();

    assert_eq!(resume(&s.ctx, &s.db), 2);
    let row = |id| s.db.lock().unwrap().operation(id).unwrap().unwrap();
    assert_eq!(row(q.id).status, OpStatus::Restored);
    assert!(row(c.id).phase.is_none());
    restore(&s.ctx, &s.db, c.id, false).unwrap();
    assert_eq!(s.files("c/p/Cache"), 2);
}

/// Windows refuses to delete an item that a program holds open.
#[cfg(windows)]
#[test]
fn a_purge_that_cannot_end_says_so_and_goes_on_later() {
    use std::os::windows::fs::OpenOptionsExt;
    let s = setup("stuck-purge");
    let r = s.run(&s.plan(&["c.cache"], CleanMethod::Quarantine));
    let op = &r.ops[0];
    let held = op.quarantine.clone().unwrap().join("payload/a.bin");
    let f = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&held)
        .unwrap();

    let out = purge(&s.ctx, &s.db, op.id, "user", &Progress::default()).unwrap();
    assert_eq!(out.failed, 1);
    let left = quarantines(&s.db).unwrap();
    assert_eq!((left.len(), left[0].files), (1, 1), "only what is left");
    assert!(left[0].bytes < op.outcome.bytes);
    assert_eq!(resume(&s.ctx, &s.db), 0, "it did not end");

    drop(f);
    assert_eq!(resume(&s.ctx, &s.db), 1);
    assert!(quarantines(&s.db).unwrap().is_empty());
}
