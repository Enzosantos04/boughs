-- Work that a session plans to give to others.
CREATE TABLE tasks (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    owner_id TEXT NOT NULL REFERENCES sessions (id) ON DELETE CASCADE,
    prompt TEXT NOT NULL,
    -- IDs of the tasks that must succeed first, as a JSON list.
    depends_on TEXT NOT NULL,
    -- The last session that got it. NULL if none did.
    session_id TEXT
);

CREATE INDEX tasks_by_owner ON tasks (owner_id);
