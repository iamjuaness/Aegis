//! SQLite y persistencia. Una fila de SQLite nunca es una autorización válida.
use aegis_core::JobStatus;
use rusqlite::Connection;

/// Migraciones en orden; `PRAGMA user_version` guarda cuántas se aplicaron.
const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/0001_init.sql"),
    include_str!("../migrations/0002_scan_summary.sql"),
];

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
