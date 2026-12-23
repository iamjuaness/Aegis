//! Scheduled cleanup. It runs only the rules that the user enabled, and only rules that are
//! safe, low risk and undoable (quarantine). It cannot enable a rule or widen the scope by itself.
//! Without an enabled rule, a run only scans and saves a snapshot.
use crate::cleanup::{execute, plan, CleanMethod, Context, Plan};
use crate::error::{AppError, Result};
use crate::intelligence::{self, Report};
use crate::{insights, logging, scan};
use aegis_core::{JobStatus, PlanStatus, SafetyClass};
use aegis_rules::{Catalog, Method, Os, Risk, Rule};
use aegis_storage::Storage;
use serde::{Deserialize, Serialize};
use std::{
    path::PathBuf,
    sync::{atomic::AtomicBool, Mutex},
};

const MIN_DAYS: u32 = 1;
const MAX_DAYS: u32 = 90;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Config {
    pub enabled: bool,
    pub days: u32,
    /// Rule ids that the user enabled.
    pub rules: Vec<String>,
    /// Also run when no window of Aegis is open. Off until the user selects it.
    #[serde(default)]
    pub background: bool,
}

/// A rule that the user can enable for the schedule.
#[derive(Debug, Clone, Serialize)]
pub struct Candidate {
    pub id: String,
    pub name: aegis_rules::Text,
}

/// Rules that a schedule can run: safe, low risk, cleanable, no tool command, this OS. The
/// schedule always quarantines, so every run can be undone.
pub fn candidates(cat: &Catalog) -> Vec<&Rule> {
    cat.rules
        .iter()
        .filter(|r| {
            r.safety == SafetyClass::Safe
                && r.risk == Risk::Low
                && r.method != Method::None
                && r.command.is_empty()
                && (r.os == Os::Any || r.os == Os::current())
        })
        .collect()
}

pub fn candidate_list(cat: &Catalog) -> Vec<Candidate> {
    candidates(cat)
        .into_iter()
        .map(|r| Candidate {
            id: r.id.clone(),
            name: r.name.clone(),
        })
        .collect()
}

pub fn load(db: &Mutex<Storage>) -> Config {
    let d = db.lock().unwrap_or_else(|e| e.into_inner());
    let get = |k: &str| d.setting(k).ok().flatten();
    Config {
        enabled: get("schedule_enabled").as_deref() == Some("1"),
        days: get("schedule_days")
            .and_then(|v| v.parse().ok())
            .unwrap_or(7)
            .clamp(MIN_DAYS, MAX_DAYS),
        rules: get("schedule_rules")
            .map(|v| {
                v.split(',')
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default(),
        background: get("schedule_background").as_deref() == Some("1"),
    }
}

/// Saves the config. A rule that is not a candidate is refused: the schedule never gets a
/// rule from outside the safe set.
pub fn save(db: &Mutex<Storage>, cat: &Catalog, c: &Config) -> Result<()> {
    let ok: Vec<&str> = candidates(cat).iter().map(|r| r.id.as_str()).collect();
    if let Some(bad) = c.rules.iter().find(|r| !ok.contains(&r.as_str())) {
        return Err(AppError::NotSchedulable(bad.clone()));
    }
    let d = db.lock()?;
    let put = |k: &str, v: &str| -> Result<()> { Ok(d.set_setting(k, v)?) };
    let flag = |on: bool| if on { "1" } else { "0" };
    put("schedule_enabled", flag(c.enabled))?;
    put("schedule_background", flag(c.background))?;
    put(
        "schedule_days",
        &c.days.clamp(MIN_DAYS, MAX_DAYS).to_string(),
    )?;
    put("schedule_rules", &c.rules.join(","))
}

/// A run is due when the last one is `days` old or older, or there was none.
pub fn due(last: Option<u64>, now: u64, days: u32) -> bool {
    last.is_none_or(|l| now.saturating_sub(l) >= days as u64 * 86_400)
}

/// The location to scan when a run is due now: the one of the last complete scan.
pub fn next(db: &Mutex<Storage>, now: u64) -> Option<String> {
    let c = load(db);
    let d = db.lock().ok()?;
    let last = d.setting("schedule_last").ok()?;
    let last = last.and_then(|v| v.parse().ok());
    (c.enabled && due(last, now, c.days))
        .then(|| d.last_scan_root().ok()?)
        .flatten()
}

/// Saves the time of this run. Call it after the scan started: a run that cannot start stays due.
pub fn started(db: &Mutex<Storage>, now: u64) {
    logging::info("scheduled run");
    if let Ok(d) = db.lock() {
        let _ = d.set_setting("schedule_last", &now.to_string());
    }
}

/// A run without a window, when one is due. The caller holds the lock of Aegis, so no other
/// Aegis process works now. It never deletes, like each scheduled run.
pub fn run_alone(db: &Mutex<Storage>) -> Result<()> {
    let now = crate::now();
    let Some(label) = next(db, now) else {
        return Ok(());
    };
    let roots: Vec<PathBuf> = label.split(';').map(PathBuf::from).collect();
    let roots = aegis_scanner::validate_roots(&roots)?;
    started(db, now);
    let id = db.lock()?.start_scan(&label)?;
    let go = AtomicBool::new(false);
    let done = match scan::run(&roots, None, &Default::default(), &go, |_| {}, || {}) {
        Ok(d) => d,
        Err(e) => {
            db.lock()?
                .finish_scan(id, JobStatus::Failed, &format!("{e}"))?;
            return Err(e);
        }
    };
    insights::save(db, id, &label, &done.tree);
    let summary = serde_json::to_string(&done.summary).unwrap_or_default();
    db.lock()?.finish_scan(id, JobStatus::Completed, &summary)?;
    let rules = load(db).rules;
    if rules.is_empty() {
        return Ok(());
    }
    let cat = intelligence::catalog();
    let ctx = Context::native(cat, roots)?;
    let report = intelligence::run(&done.tree);
    let Some(p) = prepare(cat, &ctx, &report, &rules, db)? else {
        logging::info("scheduled cleanup: nothing to clean");
        return Ok(());
    };
    begin(db, &p)?;
    let r = execute(cat, &ctx, db, &p, |_| {});
    logging::info(&format!(
        "scheduled cleanup plan {}: {} files, {} bytes, {} failed",
        r.plan, r.files, r.bytes, r.failed
    ));
    r.error.map_or(Ok(()), Err)
}

/// Writes in the log of actions that the schedule starts a plan.
pub fn begin(db: &Mutex<Storage>, p: &Plan) -> Result<()> {
    let d = db.lock()?;
    d.set_plan_status(p.id, PlanStatus::Confirmed, false)?;
    let what = format!("plan {}", p.id);
    Ok(d.audit("schedule", "scheduled_cleanup", &what, "started")?)
}

/// Tree nodes that the schedule may clean: findings of an enabled rule that are still safe,
/// low risk and undoable now, with something to free.
pub fn select(report: &Report, enabled: &[String]) -> Vec<u32> {
    report
        .findings
        .iter()
        .filter(|f| {
            enabled.contains(&f.rule)
                && f.safety == SafetyClass::Safe
                && f.risk == Risk::Low
                && f.method != Method::None
                && f.reclaimable > 0
        })
        .map(|f| f.node)
        .collect()
}

/// The plan of a scheduled run, or None when no enabled rule has something to clean. Only
/// quarantine operations stay in it: a rule with a tool command is never run from a schedule.
pub fn prepare(
    cat: &Catalog,
    ctx: &Context,
    report: &Report,
    enabled: &[String],
    db: &Mutex<Storage>,
) -> Result<Option<Plan>> {
    let nodes = select(report, enabled);
    if nodes.is_empty() {
        return Ok(None);
    }
    let id = db.lock()?.create_plan("quarantine")?;
    let mut p = plan(
        cat,
        ctx,
        &report.findings,
        &nodes,
        CleanMethod::Quarantine,
        id,
    );
    p.actor = "schedule";
    p.ops.retain(|o| o.method == CleanMethod::Quarantine);
    Ok(Some(p))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn candidates_are_safe_low_risk_and_undoable() {
        let cat = crate::intelligence::catalog();
        let c = candidates(cat);
        assert!(!c.is_empty());
        assert!(c
            .iter()
            .all(|r| r.safety == SafetyClass::Safe && r.risk == Risk::Low));
    }

    #[test]
    fn save_refuses_a_rule_outside_the_candidates() {
        let db = Mutex::new(Storage::open_in_memory().unwrap());
        let cat = crate::intelligence::catalog();
        let mut c = Config {
            enabled: true,
            days: 500,
            rules: vec![candidates(cat)[0].id.clone()],
            background: false,
        };
        save(&db, cat, &c).unwrap();
        let got = load(&db);
        assert_eq!((got.enabled, got.days, got.rules.len()), (true, 90, 1));
        c.rules.push("no.such.rule".into());
        assert!(save(&db, cat, &c).is_err());
        assert_eq!(load(&db).rules.len(), 1);
    }

    #[test]
    fn a_run_without_rules_only_scans() {
        let dir = std::env::temp_dir().join(format!("aegis-alone-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("f"), [1u8; 100]).unwrap();
        let db = Mutex::new(Storage::open_in_memory().unwrap());
        let count = || db.lock().unwrap().snapshots(None, 9).unwrap().len();
        let mut c = Config {
            enabled: false,
            days: 1,
            rules: Vec::new(),
            background: true,
        };
        let cat = crate::intelligence::catalog();
        let label = dir.display().to_string();
        let id = db.lock().unwrap().start_scan(&label).unwrap();
        let end = |s| db.lock().unwrap().finish_scan(id, s, "{}").unwrap();
        end(JobStatus::Completed);
        // The user did not turn it on.
        save(&db, cat, &c).unwrap();
        run_alone(&db).unwrap();
        assert_eq!(count(), 0);
        c.enabled = true;
        save(&db, cat, &c).unwrap();
        run_alone(&db).unwrap();
        assert_eq!(count(), 1);
        // The next one is not due, and nothing was cleaned.
        run_alone(&db).unwrap();
        assert_eq!(count(), 1);
        assert!(db.lock().unwrap().operations(9).unwrap().is_empty());
        assert!(dir.join("f").exists());
        std::fs::remove_dir_all(&dir).unwrap();
        // A location that is gone, for example a drive without power, stays due.
        let day = crate::now() + 2 * 86_400;
        assert_eq!(next(&db, day), Some(label));
    }

    #[test]
    fn due_after_the_interval() {
        assert!(due(None, 10, 7));
        assert!(!due(Some(0), 6 * 86_400, 7));
        assert!(due(Some(0), 7 * 86_400, 7));
    }
}
