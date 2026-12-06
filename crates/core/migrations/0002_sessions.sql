CREATE TABLE sessions (
    id              TEXT    NOT NULL PRIMARY KEY,
    created_at      INTEGER NOT NULL,
    updated_at      INTEGER NOT NULL,
    deleted_at      INTEGER,
    intention       TEXT    NOT NULL,
    location        TEXT    NOT NULL,
    rules           TEXT    NOT NULL,
    planned_minutes INTEGER NOT NULL CHECK (planned_minutes > 0),
    local_date      TEXT    NOT NULL,
    started_at      INTEGER NOT NULL,
    ended_at        INTEGER,
    status          TEXT    NOT NULL CHECK (status IN ('running', 'paused', 'completed', 'abandoned')),
    last_seen_at    INTEGER NOT NULL,
    interrupted     INTEGER NOT NULL,
    end_notified_at INTEGER,
    focused_ms      INTEGER,
    logged_at       INTEGER,
    logged_minutes  INTEGER CHECK (logged_minutes >= 0),
    quality         INTEGER CHECK (quality BETWEEN 1 AND 5),
    accomplished    TEXT    NOT NULL,
    distraction_notes TEXT  NOT NULL,
    CHECK ((status IN ('running', 'paused')) = (ended_at IS NULL))
);
-- At most one live open session: every open row indexes to the same value.
CREATE UNIQUE INDEX sessions_one_open ON sessions (ifnull(ended_at, 0))
    WHERE ended_at IS NULL AND deleted_at IS NULL;
CREATE INDEX sessions_by_date ON sessions (local_date);

CREATE TABLE session_pauses (
    id         TEXT    NOT NULL PRIMARY KEY,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    deleted_at INTEGER,
    session_id TEXT    NOT NULL REFERENCES sessions (id),
    paused_at  INTEGER NOT NULL,
    resumed_at INTEGER
);
CREATE INDEX session_pauses_by_session ON session_pauses (session_id);

CREATE TABLE distractions (
    id          TEXT    NOT NULL PRIMARY KEY,
    created_at  INTEGER NOT NULL,
    updated_at  INTEGER NOT NULL,
    deleted_at  INTEGER,
    session_id  TEXT    REFERENCES sessions (id),
    occurred_at INTEGER NOT NULL,
    local_date  TEXT    NOT NULL,
    note        TEXT    NOT NULL
);
CREATE INDEX distractions_by_date ON distractions (local_date);
