//! Cleanups of Stage 5 that are not a folder of the scan: the trash of the OS and the build
//! cache of Docker. Each one is written in the cleanup log before it starts, like the
//! operations of a plan, so the History shows it.
use aegis_cleaner::Outcome;
use aegis_providers::{docker, system, trash};
use aegis_storage::{OperationEnd, Storage};
use std::sync::Mutex;

pub const TRASH_RULE: &str = "provider.trash";
pub const DOCKER_RULE: &str = "provider.docker";

fn lock(db: &Mutex<Storage>) -> std::sync::MutexGuard<'_, Storage> {
    db.lock().unwrap_or_else(|e| e.into_inner())
}

/// Logs the start, runs `f`, logs the end. No log, no operation.
fn logged(
    db: &Mutex<Storage>,
    rule: &str,
    target: &str,
    method: &str,
    f: impl FnOnce() -> Result<Outcome, String>,
) -> Result<Outcome, String> {
    let id = {
        let db = lock(db);
        let plan = db.create_plan(method).map_err(|e| e.to_string())?;
        let _ = db.set_plan_status(plan, "Executing", false);
        let id = db
            .start_operation(plan, rule, 1, target, method)
            .map_err(|e| e.to_string())?;
        (plan, id)
    };
    let res = f();
    let (status, reason, out) = match &res {
        Ok(o) if o.failed == 0 => ("Completed", None, o.clone()),
        Ok(o) => ("PartiallyCompleted", None, o.clone()),
        Err(e) => ("Failed", Some(e.clone()), Outcome::default()),
    };
    let db = lock(db);
    let errors = serde_json::to_string(&out.errors).ok();
    let _ = db.finish_operation(
        id.1,
        &OperationEnd {
            status,
            reason: reason.as_deref(),
            files: out.files,
            bytes: out.bytes,
            failed: out.failed,
            errors: errors.as_deref(),
        },
    );
    let _ = db.set_plan_status(id.0, status, true);
    let _ = db.audit(
        method,
        target,
        &format!("{status} {}", reason.unwrap_or_default()),
    );
    res
}

/// Name of the trash in the log.
fn trash_target() -> String {
    #[cfg(windows)]
    return "Recycle Bin".into();
    #[cfg(unix)]
    return trash::home_trash()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Trash".into());
}

/// Empties the trash of the OS. The caller asks the user first: this cannot be undone.
pub fn empty_trash(db: &Mutex<Storage>) -> Result<Outcome, String> {
    logged(db, TRASH_RULE, &trash_target(), "delete", || {
        trash::empty().map_err(|e| e.to_string())
    })
}

/// Deletes the contents of one Windows system folder. The caller asks the user first: this
/// cannot be undone, and it needs administrator rights.
pub fn clean_system(db: &Mutex<Storage>, id: &str) -> Result<Outcome, String> {
    logged(db, &format!("provider.system.{id}"), id, "delete", || {
        system::clean(id).map_err(|e| e.to_string())
    })
}

/// Removes the build cache of Docker with the Docker CLI.
pub fn prune_docker(db: &Mutex<Storage>) -> Result<Outcome, String> {
    logged(db, DOCKER_RULE, "Docker build cache", "command", || {
        let before = docker::status().build_cache.unwrap_or(0);
        let run = docker::prune().map_err(|e| e.to_string())?;
        if !run.success {
            return Err(format!("{}: {}", run.command, run.output));
        }
        let after = docker::status().build_cache.unwrap_or(0);
        Ok(Outcome {
            bytes: before.saturating_sub(after),
            ..Outcome::default()
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_provider_cleanup_is_logged() {
        let db = Mutex::new(Storage::open_in_memory().unwrap());
        let ok = logged(&db, TRASH_RULE, "t", "delete", || {
            Ok(Outcome {
                files: 2,
                bytes: 10,
                ..Outcome::default()
            })
        });
        assert_eq!(ok.unwrap().files, 2);
        let bad = logged(&db, DOCKER_RULE, "d", "command", || Err("no daemon".into()));
        assert!(bad.is_err());
        let log = lock(&db).operations(10).unwrap();
        assert_eq!(log.len(), 2);
        assert_eq!((log[1].status.as_str(), log[1].files), ("Completed", 2));
        assert_eq!(log[0].status, "Failed");
        assert_eq!(log[0].reason.as_deref(), Some("no daemon"));
    }
}
