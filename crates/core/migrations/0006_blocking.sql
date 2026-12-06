CREATE TABLE blocklist (
    id         TEXT    NOT NULL PRIMARY KEY,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    deleted_at INTEGER,
    kind       TEXT    NOT NULL CHECK (kind IN ('site', 'app')),
    value      TEXT    NOT NULL,
    enabled    INTEGER NOT NULL
);
CREATE UNIQUE INDEX blocklist_unique ON blocklist (kind, value) WHERE deleted_at IS NULL;
