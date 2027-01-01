-- The order in its project, from 0, which gives the session its color. It never
-- changes, even when others are removed.
ALTER TABLE sessions ADD COLUMN place INTEGER NOT NULL DEFAULT 0;

UPDATE sessions SET place = (
    SELECT COUNT(*) FROM sessions AS other
    WHERE other.repo_path = sessions.repo_path AND other.rowid < sessions.rowid
);
