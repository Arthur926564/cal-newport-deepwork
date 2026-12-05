use std::path::Path;

use rusqlite::Connection;
use rusqlite_migration::{Migrations, M};

use crate::Result;

/// Append-only. Never edit a migration that has been committed; add a new one.
const MIGRATIONS: &[M<'static>] = &[
    M::up(include_str!("../migrations/0001_settings.sql")),
    M::up(include_str!("../migrations/0002_sessions.sql")),
    M::up(include_str!("../migrations/0003_scoreboard.sql")),
    M::up(include_str!("../migrations/0004_planner.sql")),
    M::up(include_str!("../migrations/0005_rituals.sql")),
    M::up(include_str!("../migrations/0006_blocking.sql")),
];

pub fn migrations() -> Migrations<'static> {
    Migrations::from_slice(MIGRATIONS)
}

/// Owner of the single SQLite connection.
pub struct Db {
    pub(crate) conn: Connection,
}

impl Db {
    pub fn open(path: &Path) -> Result<Self> {
        let conn = Connection::open(path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        Self::init(conn)
    }

    pub fn open_in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(mut conn: Connection) -> Result<Self> {
        conn.pragma_update(None, "foreign_keys", true)?;
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        migrations().to_latest(&mut conn)?;
        Ok(Self { conn })
    }

    pub fn conn(&self) -> &Connection {
        &self.conn
    }

    /// Run `f` atomically: commit on `Ok`, roll back on `Err`.
    pub fn transaction<T>(&mut self, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        let tx = self.conn.transaction()?;
        let out = f(&tx)?;
        tx.commit()?;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrations_are_valid() {
        migrations().validate().unwrap();
    }

    #[test]
    fn reopening_a_database_keeps_data() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.db");
        Db::open(&path)
            .unwrap()
            .conn
            .execute(
                "INSERT INTO settings VALUES ('a', 1, 1, NULL, 'k', '1')",
                [],
            )
            .unwrap();
        let again = Db::open(&path).unwrap();
        let n: i64 = again
            .conn
            .query_row("SELECT count(*) FROM settings", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1);
    }

    /// The sync-ready contract (DECISIONS.md D3), enforced for every future table.
    #[test]
    fn every_table_has_sync_columns() {
        let db = Db::open_in_memory().unwrap();
        let tables: Vec<String> = db
            .conn
            .prepare(
                "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'",
            )
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<std::result::Result<_, _>>()
            .unwrap();
        assert!(!tables.is_empty());
        for table in tables {
            let columns: Vec<(String, String, bool, i64)> = db
                .conn
                .prepare("SELECT name, type, \"notnull\", pk FROM pragma_table_info(?1)")
                .unwrap()
                .query_map([&table], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
                })
                .unwrap()
                .collect::<std::result::Result<_, _>>()
                .unwrap();
            let find = |n: &str| {
                columns
                    .iter()
                    .find(|c| c.0 == n)
                    .unwrap_or_else(|| panic!("{table}.{n} missing"))
            };
            let id = find("id");
            assert!(
                id.1 == "TEXT" && id.3 == 1,
                "{table}.id must be a TEXT primary key"
            );
            assert!(find("created_at").2, "{table}.created_at must be NOT NULL");
            assert!(find("updated_at").2, "{table}.updated_at must be NOT NULL");
            assert!(!find("deleted_at").2, "{table}.deleted_at must be nullable");
        }
    }
}
