-- The one wildly important goal. History is kept: a new goal ends the previous one.
CREATE TABLE goals (
    id         TEXT    NOT NULL PRIMARY KEY,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    deleted_at INTEGER,
    statement  TEXT    NOT NULL,
    started_on TEXT    NOT NULL,
    ended_on   TEXT
);
CREATE UNIQUE INDEX goals_one_active ON goals (ifnull(ended_on, '')) WHERE ended_on IS NULL AND deleted_at IS NULL;

-- Weekly deep-hours target. A week uses its own row, else the latest earlier one.
CREATE TABLE week_targets (
    id             TEXT    NOT NULL PRIMARY KEY,
    created_at     INTEGER NOT NULL,
    updated_at     INTEGER NOT NULL,
    deleted_at     INTEGER,
    week_start     TEXT    NOT NULL,
    target_minutes INTEGER NOT NULL CHECK (target_minutes > 0)
);
CREATE UNIQUE INDEX week_targets_by_week ON week_targets (week_start) WHERE deleted_at IS NULL;
