CREATE TABLE projects (
    path      TEXT PRIMARY KEY,
    -- Last time the user opened it.
    opened_at TEXT NOT NULL
);

-- What is known about projects from before this table.
INSERT INTO projects (path, opened_at)
SELECT repo_path, MAX(created_at) FROM sessions GROUP BY repo_path;
