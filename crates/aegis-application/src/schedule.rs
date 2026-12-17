//! Scheduled cleanup. It runs only the rules that the user enabled, and only rules that are
//! safe, low risk and undoable (quarantine). It cannot enable a rule or widen the scope by itself.
use crate::cleanup::{plan, CleanMethod, Context, Plan};
use crate::intelligence::Report;
use aegis_core::SafetyClass;
use aegis_rules::{Catalog, Method, Os, Risk, Rule};
use aegis_storage::Storage;
use serde::{Deserialize, Serialize};
use std::sync::Mutex;

const MIN_DAYS: u32 = 1;
const MAX_DAYS: u32 = 90;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Config {
    pub enabled: bool,
    pub days: u32,
    /// Rule ids that the user enabled.
    pub rules: Vec<String>,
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
    }
}

/// Saves the config. A rule that is not a candidate is refused: the schedule never gets a
/// rule from outside the safe set.
pub fn save(db: &Mutex<Storage>, cat: &Catalog, c: &Config) -> Result<(), String> {
    let ok: Vec<&str> = candidates(cat).iter().map(|r| r.id.as_str()).collect();
    if let Some(bad) = c.rules.iter().find(|r| !ok.contains(&r.as_str())) {
        return Err(format!("rule {bad} cannot be scheduled"));
    }
    let d = db.lock().map_err(|e| e.to_string())?;
    let put = |k: &str, v: &str| d.set_setting(k, v).map_err(|e| e.to_string());
    put("schedule_enabled", if c.enabled { "1" } else { "0" })?;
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
) -> Result<Option<Plan>, String> {
    let nodes = select(report, enabled);
    if nodes.is_empty() {
        return Ok(None);
    }
    let id = db
        .lock()
        .map_err(|e| e.to_string())?
        .create_plan("quarantine")
        .map_err(|e| e.to_string())?;
    let mut p = plan(cat, ctx, report, &nodes, CleanMethod::Quarantine, id);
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
        };
        save(&db, cat, &c).unwrap();
        let got = load(&db);
        assert_eq!((got.enabled, got.days, got.rules.len()), (true, 90, 1));
        c.rules.push("no.such.rule".into());
        assert!(save(&db, cat, &c).is_err());
        assert_eq!(load(&db).rules.len(), 1);
    }

    #[test]
    fn due_after_the_interval() {
        assert!(due(None, 10, 7));
        assert!(!due(Some(0), 6 * 86_400, 7));
        assert!(due(Some(0), 7 * 86_400, 7));
    }
}
