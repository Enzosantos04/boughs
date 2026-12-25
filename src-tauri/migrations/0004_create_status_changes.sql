CREATE TABLE status_changes (
    id         INTEGER PRIMARY KEY,
    session_id TEXT NOT NULL REFERENCES sessions (id) ON DELETE CASCADE,
    status     TEXT NOT NULL CHECK (status IN (
        'Starting', 'Working', 'NeedsYou', 'Done', 'Failed', 'Stopped'
    )),
    changed_at TEXT NOT NULL
);

CREATE INDEX status_changes_session_id ON status_changes (session_id);

-- What is known about sessions from before this table.
INSERT INTO status_changes (session_id, status, changed_at)
SELECT id, 'Starting', created_at FROM sessions;
INSERT INTO status_changes (session_id, status, changed_at)
SELECT id, status, updated_at FROM sessions WHERE status <> 'Starting';
