CREATE TABLE shutdown_items (
    id         TEXT    NOT NULL PRIMARY KEY,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    deleted_at INTEGER,
    position   INTEGER NOT NULL,
    text       TEXT    NOT NULL
);

-- One row per day: which items were ticked and when the shutdown was completed.
CREATE TABLE shutdowns (
    id           TEXT    NOT NULL PRIMARY KEY,
    created_at   INTEGER NOT NULL,
    updated_at   INTEGER NOT NULL,
    deleted_at   INTEGER,
    local_date   TEXT    NOT NULL,
    checked      TEXT    NOT NULL CHECK (json_valid(checked)),
    completed_at INTEGER,
    reopened_at  INTEGER
);
CREATE UNIQUE INDEX shutdowns_by_day ON shutdowns (local_date) WHERE deleted_at IS NULL;

CREATE TABLE weekly_reviews (
    id                  TEXT    NOT NULL PRIMARY KEY,
    created_at          INTEGER NOT NULL,
    updated_at          INTEGER NOT NULL,
    deleted_at          INTEGER,
    week_start          TEXT    NOT NULL,
    logged_minutes      INTEGER NOT NULL,
    target_minutes      INTEGER NOT NULL,
    went_well           TEXT    NOT NULL,
    to_change           TEXT    NOT NULL,
    next_target_minutes INTEGER,
    completed_at        INTEGER
);
CREATE UNIQUE INDEX weekly_reviews_by_week ON weekly_reviews (week_start) WHERE deleted_at IS NULL;
