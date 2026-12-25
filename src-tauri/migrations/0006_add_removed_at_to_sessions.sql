-- When the session was taken off the list. Null while it is there.
ALTER TABLE sessions ADD COLUMN removed_at TEXT;
