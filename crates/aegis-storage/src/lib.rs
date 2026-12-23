//! SQLite y persistencia. Una fila de SQLite nunca es una autorización válida.
use aegis_core::{AegisError, JobStatus, OpStatus, Phase, PlanStatus};
use rusqlite::Connection;

/// Migraciones en orden; `PRAGMA user_version` guarda cuántas se aplicaron.
const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/0001_init.sql"),
    include_str!("../migrations/0002_scan_summary.sql"),
    include_str!("../migrations/0003_cleanup.sql"),
    include_str!("../migrations/0004_snapshots.sql"),
    include_str!("../migrations/0005_integrity.sql"),
    include_str!("../migrations/0006_snapshot_files.sql"),
];

/// Size of one folder or of one large file in a snapshot.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct DirSize {
    pub path: String,
    pub bytes: u64,
    pub files: u64,
    pub is_file: bool,
}

/// Totals of one snapshot. Its folders are read with `snapshot_dirs`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct SnapshotRow {
    pub id: i64,
    pub root: String,
    /// Seconds since the Unix epoch.
    pub taken_at: i64,
    pub files: u64,
    pub bytes: u64,
    pub volume_total: u64,
    pub volume_free: u64,
}

/// One row of the cleanup log.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct OperationRow {
    pub id: i64,
    pub plan_id: i64,
    pub rule: String,
    pub rule_version: u32,
    pub target: String,
    pub method: String,
    pub status: OpStatus,
    pub reason: Option<String>,
    pub files: u64,
    pub bytes: u64,
    pub failed: u64,
    /// JSON list of item errors.
    pub errors: Option<String>,
    pub quarantine: Option<String>,
    pub started_at: String,
    pub finished_at: Option<String>,
    pub restored_at: Option<String>,
    pub purged_at: Option<String>,
    /// Who started it: `user`, `schedule` or `retention`.
    pub actor: String,
    /// Fingerprint of the quarantine contents, when Aegis knows it.
    pub digest: Option<String>,
    /// `purging` or `restoring` while that work is not complete.
    pub phase: Option<Phase>,
}

/// Final values of an operation.
pub struct OperationEnd<'a> {
    pub status: OpStatus,
    pub reason: Option<&'a str>,
    pub files: u64,
    pub bytes: u64,
    pub failed: u64,
    pub errors: Option<&'a str>,
}

const OP_COLS: &str = "id,plan_id,rule,rule_version,target,method,status,reason,files,bytes,failed,errors,quarantine,started_at,finished_at,restored_at,purged_at,actor,digest,phase";

/// A state from its text. An unknown text is an error: a newer Aegis wrote it.
fn state<T: std::str::FromStr<Err = AegisError>>(col: usize, text: String) -> rusqlite::Result<T> {
    text.parse().map_err(|e: AegisError| {
        rusqlite::Error::FromSqlConversionFailure(col, rusqlite::types::Type::Text, Box::new(e))
    })
}

fn op_row(r: &rusqlite::Row) -> rusqlite::Result<OperationRow> {
    Ok(OperationRow {
        id: r.get(0)?,
        plan_id: r.get(1)?,
        rule: r.get(2)?,
        rule_version: r.get(3)?,
        target: r.get(4)?,
        method: r.get(5)?,
        status: state(6, r.get(6)?)?,
        reason: r.get(7)?,
        files: r.get(8)?,
        bytes: r.get(9)?,
        failed: r.get(10)?,
        errors: r.get(11)?,
        quarantine: r.get(12)?,
        started_at: r.get(13)?,
        finished_at: r.get(14)?,
        restored_at: r.get(15)?,
        purged_at: r.get(16)?,
        actor: r.get(17)?,
        digest: r.get(18)?,
        phase: r
            .get::<_, Option<String>>(19)?
            .map(|p| state(19, p))
            .transpose()?,
    })
}

#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error("sqlite: {0}")]
    Sqlite(#[from] rusqlite::Error),
}

pub struct Storage {
    conn: Connection,
}

impl Storage {
    pub fn open(path: &std::path::Path) -> Result<Self, StorageError> {
        Self::migrate(Connection::open(path)?)
    }

    pub fn open_in_memory() -> Result<Self, StorageError> {
        Self::migrate(Connection::open_in_memory()?)
    }

    fn migrate(mut conn: Connection) -> Result<Self, StorageError> {
        // Deleting a snapshot must delete its folders too.
        conn.pragma_update(None, "foreign_keys", true)?;
        let applied: usize = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        for (i, sql) in MIGRATIONS.iter().enumerate().skip(applied) {
            let tx = conn.transaction()?;
            tx.execute_batch(sql)?;
            tx.pragma_update(None, "user_version", i + 1)?;
            tx.commit()?;
        }
        Ok(Self { conn })
    }

    pub fn start_scan(&self, root: &str) -> Result<i64, StorageError> {
        self.conn.execute(
            "INSERT INTO scan_jobs(root,status,started_at) VALUES(?1,?2,datetime('now'))",
            [root, &format!("{:?}", JobStatus::Running)],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn finish_scan(
        &self,
        id: i64,
        status: JobStatus,
        summary: &str,
    ) -> Result<(), StorageError> {
        self.conn.execute(
            "UPDATE scan_jobs SET status=?1, summary=?2, finished_at=datetime('now') WHERE id=?3",
            rusqlite::params![format!("{status:?}"), summary, id],
        )?;
        Ok(())
    }

    pub fn create_plan(&self, method: &str) -> Result<i64, StorageError> {
        self.conn.execute(
            "INSERT INTO cleanup_plans(method,status,created_at) VALUES(?1,'Previewed',datetime('now'))",
            [method],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// `finished` sets the end time (final states only).
    pub fn set_plan_status(
        &self,
        id: i64,
        status: PlanStatus,
        finished: bool,
    ) -> Result<(), StorageError> {
        self.conn.execute(
            "UPDATE cleanup_plans SET status=?1,
             finished_at=CASE WHEN ?2 THEN datetime('now') ELSE finished_at END WHERE id=?3",
            rusqlite::params![status.as_str(), finished, id],
        )?;
        Ok(())
    }

    /// Writes the operation before any file changes, so an interruption leaves a trace.
    pub fn start_operation(
        &self,
        plan_id: i64,
        rule: &str,
        rule_version: u32,
        target: &str,
        method: &str,
        actor: &str,
    ) -> Result<i64, StorageError> {
        self.conn.execute(
            "INSERT INTO cleanup_operations(plan_id,rule,rule_version,target,method,status,started_at,actor)
             VALUES(?1,?2,?3,?4,?5,'Executing',datetime('now'),?6)",
            rusqlite::params![plan_id, rule, rule_version, target, method, actor],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn set_quarantine(&self, id: i64, dir: &str) -> Result<(), StorageError> {
        self.conn.execute(
            "UPDATE cleanup_operations SET quarantine=?1 WHERE id=?2",
            rusqlite::params![dir, id],
        )?;
        Ok(())
    }

    pub fn set_digest(&self, id: i64, digest: &str) -> Result<(), StorageError> {
        self.conn.execute(
            "UPDATE cleanup_operations SET digest=?1 WHERE id=?2",
            rusqlite::params![digest, id],
        )?;
        Ok(())
    }

    /// Written before a quarantine changes, so that the next start can end the work.
    pub fn set_phase(&self, id: i64, phase: Option<Phase>) -> Result<(), StorageError> {
        self.conn.execute(
            "UPDATE cleanup_operations SET phase=?1 WHERE id=?2",
            rusqlite::params![phase.map(Phase::as_str), id],
        )?;
        Ok(())
    }

    /// Quarantines whose purge or restore did not end.
    pub fn unfinished_quarantines(&self) -> Result<Vec<OperationRow>, StorageError> {
        let sql = format!(
            "SELECT {OP_COLS} FROM cleanup_operations WHERE phase IS NOT NULL
             AND quarantine IS NOT NULL AND restored_at IS NULL AND purged_at IS NULL"
        );
        let mut st = self.conn.prepare(&sql)?;
        let rows = st.query_map([], op_row)?.collect::<Result<_, _>>()?;
        Ok(rows)
    }

    pub fn finish_operation(&self, id: i64, e: &OperationEnd) -> Result<(), StorageError> {
        self.conn.execute(
            "UPDATE cleanup_operations SET status=?1,reason=?2,files=?3,bytes=?4,failed=?5,errors=?6,
             finished_at=datetime('now') WHERE id=?7",
            rusqlite::params![e.status.as_str(), e.reason, e.files, e.bytes, e.failed, e.errors, id],
        )?;
        Ok(())
    }

    pub fn operation(&self, id: i64) -> Result<Option<OperationRow>, StorageError> {
        let sql = format!("SELECT {OP_COLS} FROM cleanup_operations WHERE id=?1");
        match self.conn.query_row(&sql, [id], op_row) {
            Ok(r) => Ok(Some(r)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    /// Newest first.
    pub fn operations(&self, limit: u32) -> Result<Vec<OperationRow>, StorageError> {
        let sql = format!("SELECT {OP_COLS} FROM cleanup_operations ORDER BY id DESC LIMIT ?1");
        let mut st = self.conn.prepare(&sql)?;
        let rows = st.query_map([limit], op_row)?.collect::<Result<_, _>>()?;
        Ok(rows)
    }

    /// Quarantines that can still be restored or deleted, newest first.
    pub fn live_quarantines(&self) -> Result<Vec<OperationRow>, StorageError> {
        let sql = format!(
            "SELECT {OP_COLS} FROM cleanup_operations WHERE quarantine IS NOT NULL
             AND restored_at IS NULL AND purged_at IS NULL AND finished_at IS NOT NULL
             ORDER BY id DESC"
        );
        let mut st = self.conn.prepare(&sql)?;
        let rows = st.query_map([], op_row)?.collect::<Result<_, _>>()?;
        Ok(rows)
    }

    /// Operations that a crash or a power loss stopped. Marks them `Interrupted` and gives
    /// them back for recovery.
    pub fn take_interrupted(&self) -> Result<Vec<OperationRow>, StorageError> {
        let sql = format!("SELECT {OP_COLS} FROM cleanup_operations WHERE status='Executing'");
        let rows: Vec<OperationRow> = self
            .conn
            .prepare(&sql)?
            .query_map([], op_row)?
            .collect::<Result<_, _>>()?;
        self.conn.execute(
            "UPDATE cleanup_operations SET status='Interrupted', finished_at=datetime('now')
             WHERE status='Executing'",
            [],
        )?;
        self.conn.execute(
            "UPDATE cleanup_plans SET status='Interrupted', finished_at=datetime('now')
             WHERE status IN ('Confirmed','Executing')",
            [],
        )?;
        Ok(rows)
    }

    /// Quarantines still on disk whose operation ended before `days` days ago.
    pub fn expired_quarantines(&self, days: u32) -> Result<Vec<OperationRow>, StorageError> {
        let sql = format!(
            "SELECT {OP_COLS} FROM cleanup_operations WHERE quarantine IS NOT NULL
             AND restored_at IS NULL AND purged_at IS NULL AND finished_at IS NOT NULL
             AND finished_at <= datetime('now', ?1)"
        );
        let mut st = self.conn.prepare(&sql)?;
        let rows = st
            .query_map([format!("-{days} days")], op_row)?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }

    pub fn mark_restored(&self, id: i64, files: u64, bytes: u64) -> Result<(), StorageError> {
        self.conn.execute(
            "UPDATE cleanup_operations SET restored_at=datetime('now'), status='Restored', phase=NULL,
             files=?1, bytes=?2 WHERE id=?3",
            rusqlite::params![files, bytes, id],
        )?;
        Ok(())
    }

    pub fn mark_purged(&self, id: i64) -> Result<(), StorageError> {
        self.conn.execute(
            "UPDATE cleanup_operations SET purged_at=datetime('now'), phase=NULL WHERE id=?1",
            [id],
        )?;
        Ok(())
    }

    /// Saves a snapshot and its folders in one transaction.
    pub fn add_snapshot(
        &mut self,
        scan_id: Option<i64>,
        row: &SnapshotRow,
        dirs: &[DirSize],
    ) -> Result<i64, StorageError> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO snapshots(scan_id,root,taken_at,files,bytes,volume_total,volume_free)
             VALUES(?1,?2,?3,?4,?5,?6,?7)",
            rusqlite::params![
                scan_id,
                row.root,
                row.taken_at,
                row.files,
                row.bytes,
                row.volume_total,
                row.volume_free
            ],
        )?;
        let id = tx.last_insert_rowid();
        {
            let mut st = tx.prepare(
                "INSERT OR REPLACE INTO snapshot_dirs(snapshot_id,path,bytes,files,is_file) VALUES(?1,?2,?3,?4,?5)",
            )?;
            for d in dirs {
                st.execute(rusqlite::params![id, d.path, d.bytes, d.files, d.is_file])?;
            }
        }
        tx.commit()?;
        Ok(id)
    }

    /// Newest first. `root` limits the list to one scanned location.
    pub fn snapshots(
        &self,
        root: Option<&str>,
        limit: u32,
    ) -> Result<Vec<SnapshotRow>, StorageError> {
        let mut st = self.conn.prepare(
            "SELECT id,root,taken_at,files,bytes,volume_total,volume_free FROM snapshots
             WHERE ?1 IS NULL OR root=?1 ORDER BY taken_at DESC, id DESC LIMIT ?2",
        )?;
        let rows = st
            .query_map(rusqlite::params![root, limit], |r| {
                Ok(SnapshotRow {
                    id: r.get(0)?,
                    root: r.get(1)?,
                    taken_at: r.get(2)?,
                    files: r.get(3)?,
                    bytes: r.get(4)?,
                    volume_total: r.get(5)?,
                    volume_free: r.get(6)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }

    pub fn snapshot_dirs(&self, id: i64) -> Result<Vec<DirSize>, StorageError> {
        let mut st = self.conn.prepare(
            "SELECT path,bytes,files,is_file FROM snapshot_dirs WHERE snapshot_id=?1 ORDER BY bytes DESC",
        )?;
        let rows = st
            .query_map([id], |r| {
                Ok(DirSize {
                    path: r.get(0)?,
                    bytes: r.get(1)?,
                    files: r.get(2)?,
                    is_file: r.get(3)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }

    /// Size of one folder in each snapshot of `root`, oldest first. `(taken_at, bytes)`.
    /// A snapshot without the folder is left out: it was under the size limit or absent.
    pub fn dir_history(&self, root: &str, path: &str) -> Result<Vec<(i64, u64)>, StorageError> {
        let mut st = self.conn.prepare(
            "SELECT s.taken_at, d.bytes FROM snapshots s JOIN snapshot_dirs d ON d.snapshot_id=s.id
             WHERE s.root=?1 AND d.path=?2 ORDER BY s.taken_at, s.id",
        )?;
        let rows = st
            .query_map([root, path], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }

    /// Root label of the newest completed scan.
    pub fn last_scan_root(&self) -> Result<Option<String>, StorageError> {
        match self.conn.query_row(
            "SELECT root FROM scan_jobs WHERE status='Completed' ORDER BY id DESC LIMIT 1",
            [],
            |r| r.get(0),
        ) {
            Ok(v) => Ok(Some(v)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    pub fn delete_snapshot(&self, id: i64) -> Result<(), StorageError> {
        self.conn
            .execute("DELETE FROM snapshots WHERE id=?1", [id])?;
        Ok(())
    }

    /// Keeps the newest `keep` snapshots of each root.
    pub fn prune_snapshots(&self, keep: u32) -> Result<usize, StorageError> {
        Ok(self.conn.execute(
            "DELETE FROM snapshots WHERE id IN (
               SELECT id FROM (SELECT id, ROW_NUMBER() OVER
                 (PARTITION BY root ORDER BY taken_at DESC, id DESC) AS n FROM snapshots)
               WHERE n > ?1)",
            [keep],
        )?)
    }

    pub fn audit(
        &self,
        actor: &str,
        action: &str,
        target: &str,
        outcome: &str,
    ) -> Result<(), StorageError> {
        self.conn.execute(
            "INSERT INTO audit_records(at,actor,action,target,outcome)
             VALUES(datetime('now'),?1,?2,?3,?4)",
            [actor, action, target, outcome],
        )?;
        Ok(())
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<(), StorageError> {
        self.conn.execute(
            "INSERT INTO settings(key,value) VALUES(?1,?2)
             ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            [key, value],
        )?;
        Ok(())
    }

    pub fn setting(&self, key: &str) -> Result<Option<String>, StorageError> {
        match self
            .conn
            .query_row("SELECT value FROM settings WHERE key=?1", [key], |r| {
                r.get(0)
            }) {
            Ok(v) => Ok(Some(v)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshots_roundtrip_and_prune() {
        let mut s = Storage::open_in_memory().unwrap();
        for t in 1..=3 {
            let row = SnapshotRow {
                id: 0,
                root: "C:\\".into(),
                taken_at: t,
                files: 10,
                bytes: 100 * t as u64,
                volume_total: 1000,
                volume_free: 500,
            };
            let d = [DirSize {
                path: "C:\\a".into(),
                bytes: 5,
                files: 1,
                is_file: false,
            }];
            s.add_snapshot(None, &row, &d).unwrap();
        }
        let all = s.snapshots(Some("C:\\"), 10).unwrap();
        assert_eq!(
            all.iter().map(|r| r.taken_at).collect::<Vec<_>>(),
            [3, 2, 1]
        );
        assert_eq!(s.snapshot_dirs(all[0].id).unwrap().len(), 1);
        assert_eq!(s.dir_history("C:\\", "C:\\a").unwrap().len(), 3);
        assert_eq!(s.last_scan_root().unwrap(), None);
        assert_eq!(s.prune_snapshots(2).unwrap(), 1);
        assert_eq!(s.snapshots(None, 10).unwrap().len(), 2);
        let n: i64 = s
            .conn
            .query_row("SELECT COUNT(*) FROM snapshot_dirs", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 2);
        assert!(s.snapshots(Some("D:\\"), 10).unwrap().is_empty());
    }

    #[test]
    fn migrates_and_roundtrips_settings() {
        let s = Storage::open_in_memory().unwrap();
        assert_eq!(s.setting("channel").unwrap(), None);
        s.set_setting("channel", "alpha").unwrap();
        s.set_setting("channel", "beta").unwrap();
        assert_eq!(s.setting("channel").unwrap().as_deref(), Some("beta"));
    }

    #[test]
    fn creates_all_stage0_tables() {
        let s = Storage::open_in_memory().unwrap();
        for t in ["scan_jobs", "cleanup_rules", "audit_records", "settings"] {
            let n: i64 = s
                .conn
                .query_row(
                    "SELECT count(*) FROM sqlite_master WHERE name=?1",
                    [t],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(n, 1, "falta {t}");
        }
    }

    #[test]
    fn scan_job_lifecycle() {
        let s = Storage::open_in_memory().unwrap();
        let id = s.start_scan("/data").unwrap();
        s.finish_scan(id, JobStatus::Completed, "{}").unwrap();
        let (st, sum): (String, String) = s
            .conn
            .query_row(
                "SELECT status, summary FROM scan_jobs WHERE id=?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!((st.as_str(), sum.as_str()), ("Completed", "{}"));
    }

    fn end(status: OpStatus) -> OperationEnd<'static> {
        OperationEnd {
            status,
            reason: None,
            files: 3,
            bytes: 4096,
            failed: 0,
            errors: None,
        }
    }

    #[test]
    fn cleanup_log_lifecycle() {
        let s = Storage::open_in_memory().unwrap();
        let plan = s.create_plan("quarantine").unwrap();
        let a = s
            .start_operation(plan, "r", 2, "/home/u/.cache/x", "quarantine", "user")
            .unwrap();
        s.set_quarantine(a, "/q/op-1").unwrap();
        s.finish_operation(a, &end(OpStatus::Completed)).unwrap();
        let b = s
            .start_operation(plan, "r", 2, "/home/u/.cache/y", "quarantine", "schedule")
            .unwrap();
        s.set_plan_status(plan, PlanStatus::Executing, false)
            .unwrap();
        let ops = s.operations(10).unwrap();
        assert_eq!(ops.iter().map(|o| o.id).collect::<Vec<_>>(), [b, a]);
        assert_eq!((ops[1].files, ops[1].bytes), (3, 4096));
        assert_eq!((&*ops[0].actor, &*ops[1].actor), ("schedule", "user"));
        // A crash leaves `b` running: the next start marks it interrupted.
        let lost = s.take_interrupted().unwrap();
        assert_eq!(lost.iter().map(|o| o.id).collect::<Vec<_>>(), [b]);
        assert_eq!(
            s.operation(b).unwrap().unwrap().status,
            OpStatus::Interrupted
        );
        assert!(s.take_interrupted().unwrap().is_empty());
        // Retention: nothing older than 1 day yet; everything for 0 days.
        assert!(s.expired_quarantines(1).unwrap().is_empty());
        assert_eq!(s.expired_quarantines(0).unwrap().len(), 1);
        // A purge that did not end is found again at the next start, and only until it ends.
        assert!(s.unfinished_quarantines().unwrap().is_empty());
        s.set_phase(a, Some(Phase::Purging)).unwrap();
        s.set_digest(a, "abc").unwrap();
        let open = s.unfinished_quarantines().unwrap();
        assert_eq!(s.live_quarantines().unwrap().len(), 1);
        assert_eq!(open[0].digest.as_deref(), Some("abc"));
        s.mark_purged(a).unwrap();
        assert!(s.unfinished_quarantines().unwrap().is_empty());
        assert!(s.live_quarantines().unwrap().is_empty());
        assert!(s.expired_quarantines(0).unwrap().is_empty());
        s.audit("user", "purge", "/q/op-1", "ok").unwrap();
    }

    #[test]
    fn reopen_does_not_reapply() {
        let dir = std::env::temp_dir().join(format!("aegis-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("a.db");
        Storage::open(&p).unwrap().set_setting("k", "v").unwrap();
        assert_eq!(
            Storage::open(&p).unwrap().setting("k").unwrap().as_deref(),
            Some("v")
        );
        std::fs::remove_dir_all(dir).ok();
    }
}
