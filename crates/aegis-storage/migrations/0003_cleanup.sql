CREATE TABLE cleanup_plans (
    id          INTEGER PRIMARY KEY,
    method      TEXT NOT NULL,
    status      TEXT NOT NULL,
    created_at  TEXT NOT NULL,
    finished_at TEXT
);
CREATE TABLE cleanup_operations (
    id           INTEGER PRIMARY KEY,
    plan_id      INTEGER NOT NULL REFERENCES cleanup_plans(id),
    rule         TEXT NOT NULL,
    rule_version INTEGER NOT NULL,
    target       TEXT NOT NULL,
    method       TEXT NOT NULL,
    status       TEXT NOT NULL,
    reason       TEXT,
    files        INTEGER NOT NULL DEFAULT 0,
    bytes        INTEGER NOT NULL DEFAULT 0,
    failed       INTEGER NOT NULL DEFAULT 0,
    errors       TEXT,
    quarantine   TEXT,
    started_at   TEXT NOT NULL,
    finished_at  TEXT,
    restored_at  TEXT,
    purged_at    TEXT
);
