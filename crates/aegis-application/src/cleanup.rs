//! Safe cleanup (Stage 4): plans, validation, execution, quarantine, restore and recovery.
//!
//! A cleanup empties the location of a finding and keeps the folder itself. Each operation is
//! validated when the plan is made (simulation) and again just before it runs. A denial always
//! wins. The database log is written before any file changes.
use crate::intelligence::Report;
use aegis_cleaner::{Manifest, Outcome, Size};
use aegis_core::{FileIdentity, SafetyClass};
use aegis_platform::{is_link_like, NativePlatform, Platform};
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
}

impl Context {
    pub fn native(cat: &Catalog, roots: Vec<PathBuf>) -> Result<Context, String> {
        let env = crate::intelligence::native_env();
        // Spec 4.6: a local folder (not roaming), below the user's data.
        let base = env
            .dirs
            .get("local_app_data")
            .or_else(|| env.dirs.get("data"))
            .ok_or("no local data folder")?
            .join("Aegis");
        let q = base.join("Quarantine");
        std::fs::create_dir_all(&q).map_err(|e| e.to_string())?;
        let q = std::fs::canonicalize(&q).map_err(|e| e.to_string())?;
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
    /// How this operation cleans: the plan method, or `Command` when the rule has a command
    /// and its tool is on this machine.
    pub method: CleanMethod,
    /// The command of the tool, for `Command`. Empty for the other methods.
    pub command: Vec<String>,
    /// What is in the location now (simulation). Zero when the operation is denied.
    pub size: Size,
    /// Set when the operation cannot run. It is not executed.
    pub denied: Option<DenyReason>,
    #[serde(skip)]
    identity: Option<FileIdentity>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Plan {
    pub id: i64,
    pub method: CleanMethod,
    pub ops: Vec<PlannedOp>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum OpStatus {
    Completed,
    PartiallyCompleted,
    Failed,
    Rejected,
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

#[derive(Debug, Clone, Serialize)]
pub struct PlanResult {
    pub plan: i64,
    pub status: String,
    pub ops: Vec<OpResult>,
    pub files: u64,
    pub bytes: u64,
    pub failed: u64,
    /// Error that stopped the plan before its first operation.
    pub error: Option<String>,
}

fn denied(r: DenyReason) -> Result<FileIdentity, DenyReason> {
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
) -> Result<FileIdentity, DenyReason> {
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
        if method == CleanMethod::Command {
            return denied(DenyReason::MethodNotAllowed);
        }
        let delete = method == CleanMethod::Delete;
        if let Err(r) = crate::deep::check(&ctx.env, target, rule, rule_version, delete, now_secs())
        {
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
        if !matches!(r.safety, SafetyClass::Safe | SafetyClass::Conditional) {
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
    report: &Report,
    nodes: &[u32],
    method: CleanMethod,
    id: i64,
) -> Plan {
    let ops = report
        .findings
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
            let method = if command.is_empty() {
                method
            } else {
                CleanMethod::Command
            };
            let v = validate(cat, ctx, &f.path, &f.rule, f.rule_version, None, method);
            PlannedOp {
                node: f.node,
                target: f.path.clone(),
                rule: f.rule.clone(),
                rule_version: f.rule_version,
                name: f.name.clone(),
                safety: f.safety,
                method,
                command,
                size: if v.is_ok() {
                    aegis_cleaner::size_of(&f.path)
                } else {
                    Size::default()
                },
                denied: v.as_ref().err().copied(),
                identity: v.ok(),
            }
        })
        .collect();
    Plan { id, method, ops }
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
    let _ = lock(db).set_plan_status(plan.id, "Executing", false);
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
            Ok(_) => {
                let run = match method {
                    CleanMethod::Command => run_tool(cat, &op.rule, &op.target),
                    CleanMethod::Delete if deep => Ok(aegis_cleaner::delete_item(&op.target)),
                    CleanMethod::Delete => aegis_cleaner::delete_contents(&op.target),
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
                        if deep {
                            aegis_cleaner::quarantine_item(&op.target, &dir, &m)
                        } else {
                            aegis_cleaner::quarantine_contents(&op.target, &dir, &m)
                        }
                    }
                };
                match run {
                    Ok(o) => {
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
                    status: &format!("{:?}", res.status),
                    reason: reason.as_deref(),
                    files: res.outcome.files,
                    bytes: res.outcome.bytes,
                    failed: res.outcome.failed,
                    errors: errors.as_deref(),
                },
            );
            let _ = db.audit(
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
        "Completed"
    } else if done(OpStatus::Completed) + done(OpStatus::PartiallyCompleted) > 0 {
        // Spec 6.6: a partial plan is never shown as a full success.
        "PartiallyCompleted"
    } else {
        "Failed"
    };
    let _ = lock(db).set_plan_status(plan.id, status, true);
    PlanResult {
        plan: plan.id,
        status: status.into(),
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

/// The quarantine folder of a logged operation, after the checks against tampering: it is
/// a real folder directly in the quarantine and, for a restore, its manifest agrees with the
/// log. A purge only deletes inside the quarantine, so it does not need the manifest.
fn quarantined(
    ctx: &Context,
    row: &OperationRow,
    manifest: bool,
) -> Result<(PathBuf, PathBuf), String> {
    if row.restored_at.is_some() || row.purged_at.is_some() {
        return Err("this quarantine is not on disk any more".into());
    }
    let dir = PathBuf::from(
        row.quarantine
            .as_deref()
            .ok_or("not a quarantine operation")?,
    );
    if dir.parent() != Some(ctx.quarantine.as_path()) {
        return Err("the quarantine folder is not in the quarantine of Aegis".into());
    }
    let md = std::fs::symlink_metadata(&dir).map_err(|e| e.to_string())?;
    if is_link_like(&md) || !md.is_dir() {
        return Err("the quarantine folder is not a real folder".into());
    }
    let origin = PathBuf::from(&row.target);
    if !manifest {
        return Ok((dir, origin));
    }
    let m = aegis_cleaner::read_manifest(&dir).map_err(|e| e.to_string())?;
    if m.operation != row.id || !ctx.env.same(&m.origin, &origin) {
        return Err("the manifest does not agree with the cleanup log".into());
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
pub fn restore(ctx: &Context, db: &Mutex<Storage>, id: i64) -> Result<Outcome, String> {
    let row = lock(db)
        .operation(id)
        .map_err(|e| e.to_string())?
        .ok_or("unknown operation")?;
    let (dir, origin) = quarantined(ctx, &row, true)?;
    let home = ctx.env.dirs.get("home").ok_or("no home folder")?;
    if hard_guard(&origin, home, &ctx.keep).is_some() || !no_link_on_path(&ctx.env, &origin) {
        return Err("the original location is not safe".into());
    }
    // A deep item was moved as a whole: it goes back into its parent folder.
    let dest = if row.rule.starts_with(crate::deep::PREFIX) {
        origin
            .parent()
            .ok_or("the original location has no parent")?
    } else {
        &origin
    };
    let out = aegis_cleaner::restore(&dir, dest).map_err(|e| e.to_string())?;
    let db = lock(db);
    if !dir.exists() {
        let _ = db.mark_restored(id, out.files, out.bytes);
    }
    let _ = db.audit(
        "restore",
        &row.target,
        &format!("files={} failed={}", out.files, out.failed),
    );
    Ok(out)
}

/// Deletes a quarantine for good.
pub fn purge(ctx: &Context, db: &Mutex<Storage>, id: i64) -> Result<Outcome, String> {
    let row = lock(db)
        .operation(id)
        .map_err(|e| e.to_string())?
        .ok_or("unknown operation")?;
    let (dir, _) = quarantined(ctx, &row, false)?;
    let out = aegis_cleaner::purge(&dir).map_err(|e| e.to_string())?;
    let db = lock(db);
    if !dir.exists() {
        let _ = db.mark_purged(id);
    }
    let _ = db.audit(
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
        let db = lock(db);
        if let Some(s) = held {
            let _ = db.finish_operation(
                r.id,
                &OperationEnd {
                    status: "Interrupted",
                    reason: Some("the cleanup stopped before the end"),
                    files: s.files,
                    bytes: s.allocated,
                    failed: 0,
                    errors: None,
                },
            );
        }
        let _ = db.audit("recover", &r.target, "Interrupted");
    }
    rows.len()
}

/// Retention policy: purges the quarantines older than `days`.
pub fn apply_retention(ctx: &Context, db: &Mutex<Storage>, days: u32) -> usize {
    let rows = lock(db).expired_quarantines(days).unwrap_or_default();
    rows.iter().filter(|r| purge(ctx, db, r.id).is_ok()).count()
}

#[cfg(test)]
mod tests;
