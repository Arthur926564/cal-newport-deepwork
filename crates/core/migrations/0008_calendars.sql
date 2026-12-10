-- Timetables imported from .ics files (D29). Each occurrence of an event is one row, copied
-- into a day as a commitment when that day is planned; the copy remembers its event
-- (`plan_blocks.event_id`), as a weekly rule's copy remembers its rule.
CREATE TABLE calendars (
    id          TEXT    NOT NULL PRIMARY KEY,
    created_at  INTEGER NOT NULL,
    updated_at  INTEGER NOT NULL,
    deleted_at  INTEGER,
    -- The calendar's own name (X-WR-CALNAME), else the file name without ".ics".
    name        TEXT    NOT NULL,
    file_name   TEXT    NOT NULL,
    -- Last import or update, epoch ms.
    imported_at INTEGER NOT NULL
);

CREATE TABLE calendar_events (
    id          TEXT    NOT NULL PRIMARY KEY,
    created_at  INTEGER NOT NULL,
    updated_at  INTEGER NOT NULL,
    deleted_at  INTEGER,
    calendar_id TEXT    NOT NULL REFERENCES calendars (id),
    -- The event's UID and this occurrence's original start (as a RECURRENCE-ID names it):
    -- together they find the same lecture again when the file is updated.
    uid         TEXT    NOT NULL,
    occurrence  TEXT    NOT NULL,
    -- Local wall time in the app's time zone, "YYYY-MM-DDTHH:MM" (fixed width, so text order
    -- is time order). Which plan day it lands on depends on the day-start hour at the time.
    local_start TEXT    NOT NULL,
    local_end   TEXT    NOT NULL,
    -- "SUMMARY · LOCATION".
    title       TEXT    NOT NULL,
    CHECK (local_start < local_end)
);
CREATE INDEX calendar_events_by_start ON calendar_events (local_start) WHERE deleted_at IS NULL;
CREATE INDEX calendar_events_by_calendar ON calendar_events (calendar_id, local_start);

ALTER TABLE plan_blocks ADD COLUMN event_id TEXT;
CREATE INDEX plan_blocks_by_event ON plan_blocks (event_id) WHERE event_id IS NOT NULL;
