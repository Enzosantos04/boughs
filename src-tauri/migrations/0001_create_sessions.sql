CREATE TABLE sessions (
    id                TEXT PRIMARY KEY,
    agent             TEXT NOT NULL,
    claude_session_id TEXT NOT NULL,
    repo_path         TEXT NOT NULL,
    status            TEXT NOT NULL CHECK (status IN (
        'Starting', 'Working', 'NeedsYou', 'Done', 'Failed', 'Stopped'
    )),
    created_at        TEXT NOT NULL,
    updated_at        TEXT NOT NULL
);
