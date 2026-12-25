-- Null in sessions created before worktrees existed.
ALTER TABLE sessions ADD COLUMN worktree_path TEXT;
ALTER TABLE sessions ADD COLUMN branch TEXT;
ALTER TABLE sessions ADD COLUMN base_branch TEXT;

CREATE UNIQUE INDEX sessions_worktree_path ON sessions (worktree_path);
