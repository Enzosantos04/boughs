-- The ones the user made. The built-in ones are in the interface.
CREATE TABLE themes (
    id TEXT PRIMARY KEY,
    -- The whole theme, as JSON.
    value TEXT NOT NULL
);
