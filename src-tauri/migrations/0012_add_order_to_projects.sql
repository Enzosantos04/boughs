-- Where the user put it, from the top. A tie goes to the last one opened.
ALTER TABLE projects ADD COLUMN position INTEGER NOT NULL DEFAULT 0;
-- When the project was taken off the list. Null while it is there.
ALTER TABLE projects ADD COLUMN removed_at TEXT;

-- The order from before this column: the last opened first.
UPDATE projects SET position = (
    SELECT COUNT(*) FROM projects AS other
    WHERE other.opened_at > projects.opened_at
        OR (other.opened_at = projects.opened_at AND other.path < projects.path)
);
