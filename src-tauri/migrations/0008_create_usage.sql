-- How much of each limit of the account was used, as last reported by the agent.
CREATE TABLE usage (
    agent        TEXT NOT NULL,
    -- Length of the limit, which tells the 5-hour one from the 7-day one.
    minutes      INTEGER NOT NULL,
    used_percent REAL NOT NULL,
    resets_at    TEXT NOT NULL,
    updated_at   TEXT NOT NULL,
    PRIMARY KEY (agent, minutes)
);
