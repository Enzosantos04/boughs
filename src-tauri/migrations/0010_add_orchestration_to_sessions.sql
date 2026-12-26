-- The session that started this one. NULL if it was the user.
ALTER TABLE sessions ADD COLUMN parent_id TEXT;
-- What it reported at the end of its work: Succeeded or Failed. NULL until then.
ALTER TABLE sessions ADD COLUMN outcome TEXT;
ALTER TABLE sessions ADD COLUMN report TEXT;
