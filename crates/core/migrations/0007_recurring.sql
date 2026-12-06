-- Weekly rules that fill days with a block: "TA CS-200, Tuesdays 14:15–16:00, until 19 Dec".
-- A rule copies its block into a day the first time that day is planned; from then on the
-- copy is an ordinary block that remembers its rule (`plan_blocks.recurring_id`).
CREATE TABLE recurring_blocks (
    id         TEXT    NOT NULL PRIMARY KEY,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    deleted_at INTEGER,
    kind       TEXT    NOT NULL
               CHECK (kind IN ('deep', 'shallow', 'break', 'admin', 'commitment')),
    title      TEXT    NOT NULL,
    -- ISO weekdays as a JSON array, 1 = Monday: [2, 4].
    weekdays   TEXT    NOT NULL CHECK (json_valid(weekdays)),
    start_min  INTEGER NOT NULL,
    end_min    INTEGER NOT NULL,
    -- Local dates, both inclusive; no end date repeats until stopped.
    starts_on  TEXT    NOT NULL,
    ends_on    TEXT,
    CHECK (start_min < end_min)
);

-- Plan blocks gain the 'commitment' kind (lectures, TA hours: fixed, never deep) and a link
-- to the rule they came from. SQLite cannot change a CHECK in place, so rebuild the table.
CREATE TABLE plan_blocks_new (
    id           TEXT    NOT NULL PRIMARY KEY,
    created_at   INTEGER NOT NULL,
    updated_at   INTEGER NOT NULL,
    deleted_at   INTEGER,
    revision_id  TEXT    NOT NULL REFERENCES plan_revisions (id),
    key          TEXT    NOT NULL,
    kind         TEXT    NOT NULL
                 CHECK (kind IN ('deep', 'shallow', 'break', 'admin', 'commitment')),
    title        TEXT    NOT NULL,
    start_min    INTEGER NOT NULL,
    end_min      INTEGER NOT NULL,
    recurring_id TEXT,
    CHECK (start_min < end_min)
);
INSERT INTO plan_blocks_new
       (id, created_at, updated_at, deleted_at, revision_id, key, kind, title, start_min, end_min)
SELECT  id, created_at, updated_at, deleted_at, revision_id, key, kind, title, start_min, end_min
  FROM plan_blocks;
DROP TABLE plan_blocks;
ALTER TABLE plan_blocks_new RENAME TO plan_blocks;
CREATE INDEX plan_blocks_by_revision ON plan_blocks (revision_id);
CREATE INDEX plan_blocks_by_recurring ON plan_blocks (recurring_id) WHERE recurring_id IS NOT NULL;
