-- When the session was merged. Null if it was not, or if it was resumed after that.
ALTER TABLE sessions ADD COLUMN merged_at TEXT;
