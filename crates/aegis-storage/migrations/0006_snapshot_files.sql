-- A snapshot also keeps the largest files, not only the folders.
ALTER TABLE snapshot_dirs ADD COLUMN is_file INTEGER NOT NULL DEFAULT 0;
