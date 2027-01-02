-- The files where the agents save their conversations, and how far each was read.
CREATE TABLE token_files (
    id           INTEGER PRIMARY KEY,
    agent        TEXT NOT NULL,
    -- Stays the same if the agent moves the file.
    name         TEXT NOT NULL,
    -- In bytes.
    position     INTEGER NOT NULL,
    -- The same for a conversation and its subagents.
    conversation TEXT NOT NULL,
    folder       TEXT NOT NULL,
    -- The last one in use.
    model        TEXT NOT NULL,
    UNIQUE (agent, name)
);

-- How many tokens each response used. They stay when the agent deletes the file.
CREATE TABLE responses (
    agent            TEXT NOT NULL,
    id               TEXT NOT NULL,
    file             INTEGER NOT NULL REFERENCES token_files (id) ON DELETE CASCADE,
    -- In seconds since 1970.
    at               INTEGER NOT NULL,
    model            TEXT NOT NULL,
    is_fast          INTEGER NOT NULL,
    -- Whether the prompt was long enough to have another price.
    is_long          INTEGER NOT NULL,
    input            INTEGER NOT NULL,
    cache_write      INTEGER NOT NULL,
    cache_write_long INTEGER NOT NULL,
    cache_read       INTEGER NOT NULL,
    output           INTEGER NOT NULL,
    PRIMARY KEY (agent, id)
) WITHOUT ROWID;
