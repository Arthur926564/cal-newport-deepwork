-- A day's plan is a sequence of revisions; only the latest one is edited.
CREATE TABLE plan_revisions (
    id          TEXT    NOT NULL PRIMARY KEY,
    created_at  INTEGER NOT NULL,
    updated_at  INTEGER NOT NULL,
    deleted_at  INTEGER,
    local_date  TEXT    NOT NULL,
    number      INTEGER NOT NULL CHECK (number >= 1),
    -- Minute (from local midnight) before which this revision is locked; NULL for the first.
    replan_from INTEGER
);
CREATE UNIQUE INDEX plan_revisions_by_day ON plan_revisions (local_date, number) WHERE deleted_at IS NULL;

CREATE TABLE plan_blocks (
    id          TEXT    NOT NULL PRIMARY KEY,
    created_at  INTEGER NOT NULL,
    updated_at  INTEGER NOT NULL,
    deleted_at  INTEGER,
    revision_id TEXT    NOT NULL REFERENCES plan_revisions (id),
    -- Stable across revisions: the same block re-planned keeps its key.
    key         TEXT    NOT NULL,
    kind        TEXT    NOT NULL CHECK (kind IN ('deep', 'shallow', 'break', 'admin')),
    title       TEXT    NOT NULL,
    start_min   INTEGER NOT NULL,
    end_min     INTEGER NOT NULL,
    CHECK (start_min < end_min)
);
CREATE INDEX plan_blocks_by_revision ON plan_blocks (revision_id);

ALTER TABLE sessions ADD COLUMN plan_block_key TEXT;
