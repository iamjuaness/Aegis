CREATE TABLE snapshots (
    id           INTEGER PRIMARY KEY,
    scan_id      INTEGER REFERENCES scan_jobs(id),
    root         TEXT NOT NULL,
    taken_at     INTEGER NOT NULL,
    files        INTEGER NOT NULL,
    bytes        INTEGER NOT NULL,
    volume_total INTEGER NOT NULL DEFAULT 0,
    volume_free  INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX snapshots_root ON snapshots(root, taken_at);
CREATE TABLE snapshot_dirs (
    snapshot_id INTEGER NOT NULL REFERENCES snapshots(id) ON DELETE CASCADE,
    path        TEXT NOT NULL,
    bytes       INTEGER NOT NULL,
    files       INTEGER NOT NULL,
    PRIMARY KEY (snapshot_id, path)
);
