-- Null when the session was started without one.
ALTER TABLE sessions ADD COLUMN prompt TEXT;
