-- Who started the operation: user, schedule or retention.
ALTER TABLE cleanup_operations ADD COLUMN actor TEXT NOT NULL DEFAULT 'user';
-- Fingerprint of the quarantine contents. NULL for a quarantine from before this version.
ALTER TABLE cleanup_operations ADD COLUMN digest TEXT;
-- Change of the quarantine that runs now: purging or restoring. An interruption leaves it.
ALTER TABLE cleanup_operations ADD COLUMN phase TEXT;
ALTER TABLE audit_records ADD COLUMN actor TEXT NOT NULL DEFAULT 'user';
CREATE INDEX cleanup_operations_live ON cleanup_operations(finished_at)
    WHERE quarantine IS NOT NULL AND restored_at IS NULL AND purged_at IS NULL;
