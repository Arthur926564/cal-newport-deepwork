CREATE TABLE settings (
    id         TEXT    NOT NULL PRIMARY KEY,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    deleted_at INTEGER,
    key        TEXT    NOT NULL,
    value      TEXT    NOT NULL CHECK (json_valid(value))
);
CREATE UNIQUE INDEX settings_key ON settings (key) WHERE deleted_at IS NULL;
