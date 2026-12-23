//! Safe cleanup (Stage 4): plans, validation, execution, quarantine, restore and recovery.
//!
//! A cleanup empties the location of a finding and keeps the folder itself. Each operation is
//! validated when the plan is made (simulation) and again just before it runs. A denial always
//! wins. The database log is written before any file changes.
use crate::{
    error::{AppError, Result},
    intelligence::Finding,
};
use aegis_cleaner::{Manifest, Outcome, Progress, Size};
pub use aegis_core::OpStatus;
use aegis_core::{FileIdentity, Phase, PlanStatus, SafetyClass};
use aegis_platform::{is_link_like, NativePlatform, Platform};
use aegis_providers::apps::Programs;
use aegis_rules::{detect_apps, AppStatus, Catalog, Env, Kind, Matcher, Method, Text};
use aegis_security::{hard_guard, Candidate, Decision, DenyReason, Policy};
use aegis_storage::{OperationEnd, OperationRow, Storage};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};

/// Item errors sent to the UI for each operation. The log keeps them too.
const UI_ERRORS: usize = 20;
/// Longest time that the command of a tool can run.
const TOOL_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(600);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CleanMethod {
    /// Move to the quarantine of Aegis. It can be restored.
    Quarantine,
    /// Delete for good. Only for rules that allow it.
    Delete,
    /// Run the own command of the tool that owns the location (rule `command`). It cannot be
    /// undone. The plan selects it for each operation when the tool is on this machine.
    Command,
}

impl CleanMethod {
    fn as_str(self) -> &'static str {
        match self {
            CleanMethod::Quarantine => "quarantine",
            CleanMethod::Delete => "delete",
            CleanMethod::Command => "command",
        }
    }
}

/// Machine state that the validation uses. Make a new one for each plan and each execution:
/// the applications can start or stop at any time.
pub struct Context {
    pub env: Env,
    pub apps: Vec<AppStatus>,
    /// Roots of the scan: nothing outside them is cleaned.
    pub roots: Vec<PathBuf>,
    /// Canonical quarantine folder. It exists.
    pub quarantine: PathBuf,
    /// Folders that a cleanup must never touch (the data of Aegis).
    pub keep: Vec<PathBuf>,
    /// The programs on this computer. Empty: no folder counts as left over.
    pub programs: Programs,
}

impl Context {
    pub fn native(cat: &Catalog, roots: Vec<PathBuf>) -> Result<Context> {
        let env = crate::intelligence::native_env();
        // Spec 4.6: a local folder (not roaming), below the user's data.
        let base = env
            .dirs
            .get("local_app_data")
            .or_else(|| env.dirs.get("data"))
            .ok_or_else(|| AppError::Internal("no local data folder".into()))?
            .join("Aegis");
        let q = base.join("Quarantine");
        std::fs::create_dir_all(&q)?;
        let q = std::fs::canonicalize(&q)?;
        let mut keep = vec![base];
        keep.extend(NativePlatform.user_data_dir().ok());
        let apps = detect_apps(
            cat,
            &env,
            |p| std::fs::symlink_metadata(p).is_ok(),
            &aegis_platform::running_processes(),
        );
        Ok(Context {
            env,
            apps,
            roots,
            quarantine: q,
            keep,
            programs: Programs::native(),
        })
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct PlannedOp {
    pub node: u32,
    pub target: PathBuf,
    pub rule: String,
    pub rule_version: u32,
    pub name: Text,
    pub safety: SafetyClass,
    /// How this operation cleans: the plan method, `Command` when the rule has a command and
    /// its tool is on this machine, or `Quarantine` when the rule does not allow a deletion.
    pub method: CleanMethod,
    /// The command of the tool, for `Command`. Empty for the other methods.
    pub command: Vec<String>,
    /// What is in the location now (simulation). Zero when the operation is denied.
    pub size: Size,
    /// Bytes that the operation frees. Less than the size when files have other hard links.
    pub frees: u64,
    /// Set when the operation cannot run. It is not executed.
    pub denied: Option<DenyReason>,
    #[serde(skip)]
    identity: Option<FileIdentity>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Plan {
    pub id: i64,
    /// Who made the plan, for the log: `user` or `schedule`.
    #[serde(skip)]
    pub actor: &'static str,
    pub method: CleanMethod,
    pub ops: Vec<PlannedOp>,
}

#[derive(Debug, Clone, Serialize)]
pub struct OpResult {
    pub id: i64,
    pub node: u32,
    pub target: PathBuf,
    pub rule: String,
    pub status: OpStatus,
    pub reason: Option<DenyReason>,
    /// Error of the operation as a whole (for example, the folder cannot be read).
    pub error: Option<String>,
    pub outcome: Outcome,
    pub quarantine: Option<PathBuf>,
    /// What is still in the location after the operation.
    pub remaining: Size,
}

#[derive(Debug, Serialize)]
pub struct PlanResult {
    pub plan: i64,
    pub status: PlanStatus,
    pub ops: Vec<OpResult>,
    pub files: u64,
    pub bytes: u64,
    pub failed: u64,
    /// Error that stopped the plan before its first operation.
    pub error: Option<AppError>,
}

fn denied(r: DenyReason) -> std::result::Result<FileIdentity, DenyReason> {
    Err(r)
}

/// All the checks of spec 4.3 and 4.4 for one location. Returns its identity now.
pub fn validate(
    cat: &Catalog,
    ctx: &Context,
    target: &Path,
    rule: &str,
    rule_version: u32,
    planned: Option<FileIdentity>,
    method: CleanMethod,
) -> std::result::Result<FileIdentity, DenyReason> {
    let Some(home) = ctx.env.dirs.get("home") else {
        return denied(DenyReason::OutOfScope);
    };
    if let Some(r) = hard_guard(target, home, &ctx.keep) {
        return denied(r);
    }
    let Ok(md) = std::fs::symlink_metadata(target) else {
        return denied(DenyReason::Missing);
    };
    // The location must be a real folder, and its canonical path must be the same path: a
    // link anywhere in the path changes the canonical form.
    let deep = rule.starts_with(crate::deep::PREFIX);
    // A deep item can be a file. Its path must still hold no link.
    if is_link_like(&md) || !(md.is_dir() || deep && md.is_file()) {
        return denied(DenyReason::LinkInPath);
    }
    match std::fs::canonicalize(target) {
        Ok(c) if ctx.env.same(&c, target) => {}
        _ => return denied(DenyReason::LinkInPath),
    }
    if deep {
        let left = rule == crate::leftover::RULE;
        let data = rule == crate::apps::RULE;
        // Data of a program can only go to quarantine.
        if method == CleanMethod::Command || (left || data) && method != CleanMethod::Quarantine {
            return denied(DenyReason::MethodNotAllowed);
        }
        let now = now_secs();
        let r = if left {
            crate::leftover::check(&ctx.env, &ctx.programs, target, rule_version, now)
        } else if data {
            let running = aegis_platform::running_processes();
            crate::apps::check(&ctx.env, &ctx.programs, &running, target, rule_version)
        } else {
            crate::deep::check(&ctx.env, target, rule, rule_version, now)
        };
        if let Err(r) = r {
            return denied(r);
        }
    } else {
        let m = Matcher::new(cat, &ctx.env, &ctx.apps);
        let Some(r) = m.classify(target) else {
            return denied(DenyReason::Unknown);
        };
        if r.kind == Kind::Protected {
            return denied(DenyReason::Protected);
        }
        if r.id != rule || r.version != rule_version {
            return denied(DenyReason::RuleChanged);
        }
        // A Review rule runs only because the user selected the item by hand: a report never
        // recommends it and the schedule never runs it.
        if matches!(r.safety, SafetyClass::Protected | SafetyClass::Forbidden) {
            return denied(DenyReason::NotCleanable);
        }
        let method_ok = match method {
            CleanMethod::Quarantine => r.method != Method::None,
            CleanMethod::Delete => r.method == Method::DirectDelete,
            CleanMethod::Command => !r.command.is_empty(),
        };
        if !method_ok {
            return denied(DenyReason::MethodNotAllowed);
        }
        let running = |a: &str| ctx.apps.iter().any(|s| s.id == a && s.running);
        if r.close_app && r.app.as_deref().is_some_and(running) {
            return denied(DenyReason::AppRunning);
        }
    }
    let Ok(now) = NativePlatform.file_identity(target) else {
        return denied(DenyReason::Missing);
    };
    // Second, independent check: scope, protected locations and identity (aegis-security).
    let policy = Policy {
        scope: ctx.roots.clone(),
        protected: ctx.env.protected_paths(cat),
        authorized: vec![target.to_path_buf()],
    };
    let c = Candidate {
        path: target,
        identity_at_scan: planned.unwrap_or(now),
        identity_now: now,
    };
    if let Decision::Deny(r) = policy.evaluate(&c) {
        return denied(r);
    }
    if method == CleanMethod::Quarantine {
        let q = NativePlatform.file_identity(&ctx.quarantine);
        if q.map_or(true, |q| q.volume != now.volume) {
            return denied(DenyReason::CrossVolume);
        }
    }
    Ok(now)
}

/// Simulation: the operations for the selected findings, with what each one would remove
/// now and why it would be denied. Nothing changes on disk.
pub fn plan(
    cat: &Catalog,
    ctx: &Context,
    findings: &[Finding],
    nodes: &[u32],
    method: CleanMethod,
    id: i64,
) -> Plan {
    let ops = findings
        .iter()
        .filter(|f| nodes.contains(&f.node))
        .map(|f| {
            // Spec, Stage 5: the own mechanism of the tool first, when the tool is here.
            let command = cat
                .rules
                .iter()
                .find(|r| r.id == f.rule)
                .map(|r| r.command.clone())
                .filter(|c| {
                    c.first()
                        .is_some_and(|p| aegis_providers::tool::find(p).is_some())
                })
                .unwrap_or_default();
            let mut method = if command.is_empty() {
                method
            } else {
                CleanMethod::Command
            };
            let check = |method| validate(cat, ctx, &f.path, &f.rule, f.rule_version, None, method);
            let mut v = check(method);
            // One plan can hold both: what cannot be deleted for good goes to quarantine.
            if method == CleanMethod::Delete && v == Err(DenyReason::MethodNotAllowed) {
                method = CleanMethod::Quarantine;
                v = check(method);
            }
            let size = if v.is_ok() {
                aegis_cleaner::size_of(&f.path)
            } else {
                Size::default()
            };
            PlannedOp {
                node: f.node,
                target: f.path.clone(),
                rule: f.rule.clone(),
                rule_version: f.rule_version,
                name: f.name.clone(),
                safety: f.safety,
                method,
                command,
                frees: size
                    .allocated
                    .saturating_sub(f.allocated.saturating_sub(f.reclaimable)),
                size,
                denied: v.as_ref().err().copied(),
                identity: v.ok(),
            }
        })
        .collect();
    Plan {
        id,
        actor: "user",
        method,
        ops,
    }
}

fn lock(db: &Mutex<Storage>) -> std::sync::MutexGuard<'_, Storage> {
    // A panic in another thread does not make the log useless.
    db.lock().unwrap_or_else(|e| e.into_inner())
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn reason_str(r: DenyReason) -> String {
    serde_json::to_value(r)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

/// Runs a confirmed plan. Each operation is validated again, logged, and reported to
/// `on_op` with its real result.
pub fn execute(
    cat: &Catalog,
    ctx: &Context,
    db: &Mutex<Storage>,
    plan: &Plan,
    mut on_op: impl FnMut(&OpResult),
) -> PlanResult {
    let _ = lock(db).set_plan_status(plan.id, PlanStatus::Executing, false);
    let mut results = Vec::new();
    for op in &plan.ops {
        let method = op.method;
        let deep = op.rule.starts_with(crate::deep::PREFIX);
        let id = match lock(db).start_operation(
            plan.id,
            &op.rule,
            op.rule_version,
            &op.target.to_string_lossy(),
            method.as_str(),
            plan.actor,
        ) {
            Ok(id) => id,
            // No log, no operation.
            Err(_) => continue,
        };
        let mut res = OpResult {
            id,
            node: op.node,
            target: op.target.clone(),
            rule: op.rule.clone(),
            status: OpStatus::Rejected,
            reason: None,
            error: None,
            outcome: Outcome::default(),
            quarantine: None,
            remaining: Size::default(),
        };
        let check = match op.denied {
            Some(r) => Err(r),
            None => validate(
                cat,
                ctx,
                &op.target,
                &op.rule,
                op.rule_version,
                op.identity,
                method,
            ),
        };
        match check {
            Err(r) => res.reason = Some(r),
            Ok(seen) => {
                // The cleaner refuses the item when it is not the one that passed the checks.
                let seen = Some(seen);
                let run = match method {
                    CleanMethod::Command => run_tool(cat, &op.rule, &op.target),
                    CleanMethod::Delete if deep => aegis_cleaner::delete_item(&op.target, seen),
                    CleanMethod::Delete => aegis_cleaner::delete_contents(&op.target, seen),
                    CleanMethod::Quarantine => {
                        let dir = ctx.quarantine.join(format!("op-{id}"));
                        let _ = lock(db).set_quarantine(id, &dir.to_string_lossy());
                        let m = Manifest {
                            version: 1,
                            operation: id,
                            origin: op.target.clone(),
                            rule: op.rule.clone(),
                            rule_version: op.rule_version,
                            reason: op.name.en.clone(),
                            created: now_secs(),
                        };
                        res.quarantine = Some(dir.clone());
                        let r = if deep {
                            aegis_cleaner::quarantine_item(&op.target, seen, &dir, &m)
                        } else {
                            aegis_cleaner::quarantine_contents(&op.target, seen, &dir, &m)
                        };
                        seal(db, id, &dir);
                        r
                    }
                };
                match run {
                    Ok(mut o) => {
                        // A file with a name in another place stays on the disk.
                        o.bytes = o.bytes.saturating_sub(op.size.allocated - op.frees);
                        res.status = if o.failed == 0 {
                            OpStatus::Completed
                        } else if o.files > 0 {
                            OpStatus::PartiallyCompleted
                        } else {
                            OpStatus::Failed
                        };
                        res.outcome = o;
                    }
                    Err(e) => {
                        res.status = OpStatus::Failed;
                        res.error = Some(e.to_string());
                    }
                }
                res.remaining = aegis_cleaner::size_of(&op.target);
            }
        }
        let errors = serde_json::to_string(&res.outcome.errors).ok();
        let reason = res.reason.map(reason_str).or(res.error.clone());
        {
            let db = lock(db);
            let _ = db.finish_operation(
                id,
                &OperationEnd {
                    status: res.status,
                    reason: reason.as_deref(),
                    files: res.outcome.files,
                    bytes: res.outcome.bytes,
                    failed: res.outcome.failed,
                    errors: errors.as_deref(),
                },
            );
            let _ = db.audit(
                plan.actor,
                method.as_str(),
                &op.target.to_string_lossy(),
                &format!("{:?} {}", res.status, reason.unwrap_or_default()),
            );
        }
        res.outcome.errors.truncate(UI_ERRORS);
        on_op(&res);
        results.push(res);
    }
    let done = |s: OpStatus| results.iter().filter(|r| r.status == s).count();
    let status = if done(OpStatus::Completed) == results.len() && !results.is_empty() {
        PlanStatus::Completed
    } else if done(OpStatus::Completed) + done(OpStatus::PartiallyCompleted) > 0 {
        // Spec 6.6: a partial plan is never shown as a full success.
        PlanStatus::PartiallyCompleted
    } else {
        PlanStatus::Failed
    };
    let _ = lock(db).set_plan_status(plan.id, status, true);
    PlanResult {
        plan: plan.id,
        status,
        files: results.iter().map(|r| r.outcome.files).sum(),
        bytes: results.iter().map(|r| r.outcome.bytes).sum(),
        failed: results.iter().map(|r| r.outcome.failed).sum(),
        ops: results,
        error: None,
    }
}

/// Runs the command of the rule (from the catalog, never from the plan) and measures what
/// left the location. The tool decides what it removes; Aegis only counts it.
fn run_tool(cat: &Catalog, rule: &str, target: &Path) -> std::io::Result<Outcome> {
    let cmd = cat
        .rules
        .iter()
        .find(|r| r.id == rule)
        .map(|r| r.command.clone())
        .unwrap_or_default();
    let before = aegis_cleaner::size_of(target);
    let run = aegis_providers::tool::run(&cmd, TOOL_TIMEOUT)?;
    if !run.success {
        let why = match run.code {
            Some(c) => format!("{} stopped with code {c}: {}", run.command, run.output),
            None => format!("{} did not stop in time", run.command),
        };
        return Err(std::io::Error::other(why));
    }
    let after = aegis_cleaner::size_of(target);
    Ok(Outcome {
        files: before.files.saturating_sub(after.files),
        bytes: before.allocated.saturating_sub(after.allocated),
        failed: 0,
        errors: Vec::new(),
    })
}

/// Saves the fingerprint of a quarantine, so that a restore can see a later change.
fn seal(db: &Mutex<Storage>, id: i64, dir: &Path) {
    let print = aegis_cleaner::fingerprint(dir);
    let _ = lock(db).set_digest(id, &print);
}

/// The quarantine folder of a logged operation, after the checks against tampering: it is
/// a real folder directly in the quarantine and, for a restore, its manifest agrees with the
/// log. A purge only deletes inside the quarantine, so it does not need the manifest.
fn quarantined(ctx: &Context, row: &OperationRow, manifest: bool) -> Result<(PathBuf, PathBuf)> {
    if row.restored_at.is_some() || row.purged_at.is_some() {
        return Err(AppError::QuarantineGone);
    }
    let dir = PathBuf::from(row.quarantine.as_deref().ok_or(AppError::QuarantineGone)?);
    if dir.parent() != Some(ctx.quarantine.as_path()) {
        return Err(AppError::QuarantineInvalid("wrong folder"));
    }
    let md = std::fs::symlink_metadata(&dir)?;
    if is_link_like(&md) || !md.is_dir() {
        return Err(AppError::QuarantineInvalid("not a real folder"));
    }
    let origin = PathBuf::from(&row.target);
    if !manifest {
        return Ok((dir, origin));
    }
    let m = aegis_cleaner::read_manifest(&dir)?;
    if m.operation != row.id || !ctx.env.same(&m.origin, &origin) {
        return Err(AppError::QuarantineInvalid(
            "the manifest does not agree with the log",
        ));
    }
    Ok((dir, origin))
}

/// The nearest existing folder of `p` must be canonical: no link on the way back.
fn no_link_on_path(env: &Env, p: &Path) -> bool {
    let mut cur = p;
    loop {
        if let Ok(md) = std::fs::symlink_metadata(cur) {
            return !is_link_like(&md)
                && std::fs::canonicalize(cur).is_ok_and(|c| env.same(&c, cur));
        }
        match cur.parent() {
            Some(up) => cur = up,
            None => return false,
        }
    }
}

/// Moves a quarantine back to its location. Items that exist again stay in quarantine.
pub fn restore(
    ctx: &Context,
    db: &Mutex<Storage>,
    id: i64,
    accept_changes: bool,
) -> Result<Outcome> {
    let row = lock(db)
        .operation(id)?
        .ok_or(AppError::Unknown("operation"))?;
    if row.phase == Some(Phase::Purging) {
        return Err(AppError::PurgeStarted);
    }
    let (dir, origin) = quarantined(ctx, &row, true)?;
    let home = ctx.env.dirs.get("home").ok_or(AppError::UnsafeOrigin)?;
    if hard_guard(&origin, home, &ctx.keep).is_some() || !no_link_on_path(&ctx.env, &origin) {
        return Err(AppError::UnsafeOrigin);
    }
    // A deep item was moved as a whole: it goes back into its parent folder.
    let dest = if row.rule.starts_with(crate::deep::PREFIX) {
        origin.parent().ok_or(AppError::UnsafeOrigin)?
    } else {
        &origin
    };
    if !accept_changes
        && row
            .digest
            .is_some_and(|d| d != aegis_cleaner::fingerprint(&dir))
    {
        let _ = lock(db).audit("user", "restore", &row.target, "changed");
        return Err(AppError::QuarantineChanged);
    }
    lock(db).set_phase(id, Some(Phase::Restoring))?;
    let run = aegis_cleaner::restore(&dir, dest);
    if dir.exists() {
        // Some items stay: the quarantine is complete again with what it holds now.
        seal(db, id, &dir);
        let _ = lock(db).set_phase(id, None);
    }
    let out = run?;
    let db = lock(db);
    if !dir.exists() {
        let _ = db.mark_restored(id, out.files, out.bytes);
    }
    let _ = db.audit(
        "user",
        "restore",
        &row.target,
        &format!("files={} failed={}", out.files, out.failed),
    );
    Ok(out)
}

/// The quarantines that Aegis still has, newest first. A purge that did not end shows only
/// what is left on the disk.
pub fn quarantines(db: &Mutex<Storage>) -> Result<Vec<OperationRow>> {
    let mut rows = lock(db).live_quarantines()?;
    for r in &mut rows {
        let Some(dir) = r
            .quarantine
            .as_deref()
            .filter(|_| r.phase == Some(Phase::Purging))
        else {
            continue;
        };
        let s = aegis_cleaner::size_of(&Path::new(dir).join(aegis_cleaner::PAYLOAD));
        (r.files, r.bytes) = (s.files, s.allocated);
    }
    Ok(rows)
}

/// Deletes a quarantine for good. When it cannot end (an interruption, an item in use), the
/// next start continues it: the confirmation of the user is still valid.
pub fn purge(
    ctx: &Context,
    db: &Mutex<Storage>,
    id: i64,
    actor: &str,
    progress: &Progress,
) -> Result<Outcome> {
    let row = lock(db)
        .operation(id)?
        .ok_or(AppError::Unknown("operation"))?;
    let (dir, _) = quarantined(ctx, &row, false)?;
    // No log, no operation.
    lock(db).set_phase(id, Some(Phase::Purging))?;
    let out = aegis_cleaner::purge(&dir, progress)?;
    if let Some(e) = out.errors.first() {
        crate::logging::error(&format!(
            "purge {id}: {} items stay, first {}: {}",
            out.failed,
            e.path.display(),
            e.message
        ));
    }
    let db = lock(db);
    if !dir.exists() {
        let _ = db.mark_purged(id);
    }
    let _ = db.audit(
        actor,
        "purge",
        &dir.to_string_lossy(),
        &format!("failed={}", out.failed),
    );
    Ok(out)
}

/// At start: operations that an interruption stopped become `Interrupted`. Their quarantine
/// stays restorable, with the real size of what it holds.
pub fn recover(db: &Mutex<Storage>) -> usize {
    let rows = lock(db).take_interrupted().unwrap_or_default();
    for r in &rows {
        let q = r.quarantine.as_deref().map(Path::new);
        let held = q.map(|q| aegis_cleaner::size_of(&q.join(aegis_cleaner::PAYLOAD)));
        if let Some(q) = q {
            seal(db, r.id, q);
        }
        let db = lock(db);
        if let Some(s) = held {
            let _ = db.finish_operation(
                r.id,
                &OperationEnd {
                    status: OpStatus::Interrupted,
                    reason: Some("the cleanup stopped before the end"),
                    files: s.files,
                    bytes: s.allocated,
                    failed: 0,
                    errors: None,
                },
            );
        }
        let _ = db.audit(&r.actor, "recover", &r.target, "Interrupted");
    }
    rows.len()
}

/// At start: ends the purges and the restores that an interruption stopped. A purge goes on. A
/// restore does not: the user decides again, with what the quarantine holds now.
/// The result is the number of changes that ended. A purge that cannot end stays for the next
/// start: Windows can refuse an item until it restarts.
pub fn resume(ctx: &Context, db: &Mutex<Storage>) -> usize {
    let rows = lock(db).unfinished_quarantines().unwrap_or_default();
    let mut ended = 0;
    for r in &rows {
        let Some(dir) = r.quarantine.as_deref().map(Path::new) else {
            continue;
        };
        let gone =
            std::fs::symlink_metadata(dir).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound);
        let purging = r.phase == Some(Phase::Purging);
        // The work ended, but not its last line in the log.
        if gone && purging {
            let _ = lock(db).mark_purged(r.id);
        } else if gone {
            let _ = lock(db).mark_restored(r.id, r.files, r.bytes);
        } else if purging {
            if let Err(e) = purge(ctx, db, r.id, &r.actor, &Progress::default()) {
                crate::logging::error(&format!("purge {}: {e}", r.id));
            }
        } else {
            seal(db, r.id, dir);
            let _ = lock(db).set_phase(r.id, None);
        }
        let _ = lock(db).audit(
            &r.actor,
            "resume",
            &dir.to_string_lossy(),
            if purging { "purging" } else { "restoring" },
        );
        ended += usize::from(!purging || !dir.exists());
    }
    ended
}

/// Retention policy: purges the quarantines older than `days`.
pub fn apply_retention(ctx: &Context, db: &Mutex<Storage>, days: u32) -> usize {
    let rows = lock(db).expired_quarantines(days).unwrap_or_default();
    rows.iter()
        .filter(|r| purge(ctx, db, r.id, "retention", &Progress::default()).is_ok())
        .count()
}

#[cfg(test)]
mod tests;
