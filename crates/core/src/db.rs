use std::path::Path;

use rusqlite::Connection;
use rusqlite_migration::{Migrations, M};

use crate::{Error, Result};

/// Append-only. Never edit a migration that has been committed; add a new one.
const MIGRATIONS: &[M<'static>] = &[
    M::up(include_str!("../migrations/0001_settings.sql")),
    M::up(include_str!("../migrations/0002_sessions.sql")),
    M::up(include_str!("../migrations/0003_scoreboard.sql")),
    M::up(include_str!("../migrations/0004_planner.sql")),
    M::up(include_str!("../migrations/0005_rituals.sql")),
    M::up(include_str!("../migrations/0006_blocking.sql")),
    M::up(include_str!("../migrations/0007_recurring.sql")),
    M::up(include_str!("../migrations/0008_calendars.sql")),
];

pub fn migrations() -> Migrations<'static> {
    Migrations::from_slice(MIGRATIONS)
}

/// Owner of the single SQLite connection.
pub struct Db {
    pub(crate) conn: Connection,
}

impl Db {
    /// Open (or create) the database at `path` and bring its schema up to date. An existing
    /// database that needs migrating is first copied to `backups/` next to it.
    pub fn open(path: &Path) -> Result<Self> {
        let existed = path.exists();
        let conn = Connection::open(path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        if existed {
            backup_before_migrating(&conn, path)?;
        }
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

/// Migration backups kept next to the database; older ones are pruned.
const KEEP_MIGRATION_BACKUPS: usize = 10;

fn backup_before_migrating(conn: &Connection, path: &Path) -> Result<()> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    let latest = MIGRATIONS.len() as i64;
    let dir = path.parent().unwrap_or(Path::new(".")).join("backups");
    if version > latest {
        return Err(Error::invalid(format!(
            "Your data was saved by a newer version of Cloister (schema {version}; this version \
             knows {latest}). Install the newer version, or restore a backup from {}.",
            dir.display()
        )));
    }
    if version == 0 || version == latest {
        return Ok(());
    }
    let io = |e: std::io::Error| Error::invalid(format!("Could not back up before updating: {e}"));
    std::fs::create_dir_all(&dir).map_err(io)?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let target = dir.join(format!(
        "before-migration-{stamp}-v{version}-to-v{latest}.db"
    ));
    conn.execute("VACUUM INTO ?1", [target.display().to_string()])?;

    let mut old: Vec<_> = std::fs::read_dir(&dir)
        .map_err(io)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("before-migration-"))
        })
        .collect();
    old.sort();
    let excess = old.len().saturating_sub(KEEP_MIGRATION_BACKUPS);
    for p in &old[..excess] {
        let _ = std::fs::remove_file(p);
    }
    Ok(())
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

    /// A database created by an older version of the app, with some data in it.
    fn old_database(path: &Path, version: usize) {
        let mut conn = Connection::open(path).unwrap();
        Migrations::from_slice(&MIGRATIONS[..version])
            .to_latest(&mut conn)
            .unwrap();
        conn.execute(
            "INSERT INTO settings VALUES ('a', 1, 1, NULL, 'dayStartHour', '6')",
            [],
        )
        .unwrap();
    }

    fn backups(path: &Path) -> Vec<std::path::PathBuf> {
        std::fs::read_dir(path.parent().unwrap().join("backups"))
            .map(|d| d.map(|e| e.unwrap().path()).collect())
            .unwrap_or_default()
    }

    #[test]
    fn migrating_an_existing_database_backs_it_up_first() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("deepwork.db");
        old_database(&path, 3);
        Db::open(&path).unwrap();
        let made = backups(&path);
        assert_eq!(made.len(), 1);
        let name = made[0].file_name().unwrap().to_str().unwrap().to_owned();
        assert!(
            name.ends_with(&format!("-v3-to-v{}.db", MIGRATIONS.len())),
            "{name}"
        );
        // The backup is the old database, data included.
        let copy = Connection::open(&made[0]).unwrap();
        let v: i64 = copy
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        let rows: i64 = copy
            .query_row("SELECT count(*) FROM settings", [], |r| r.get(0))
            .unwrap();
        assert_eq!((v, rows), (3, 1));
        // Up to date now: opening again makes no new backup.
        Db::open(&path).unwrap();
        assert_eq!(backups(&path).len(), 1);
    }

    #[test]
    fn plan_blocks_survive_the_commitment_kind_migration() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("deepwork.db");
        old_database(&path, 6);
        Connection::open(&path)
            .unwrap()
            .execute_batch(
                "INSERT INTO plan_revisions VALUES ('r', 1, 1, NULL, '2026-12-01', 1, NULL);
                 INSERT INTO plan_blocks VALUES ('b', 1, 2, NULL, 'r', 'k', 'deep', 'Thesis', 540, 600);
                 INSERT INTO plan_blocks VALUES ('c', 1, 3, 9, 'r', 'k2', 'admin', 'Mail', 600, 615);",
            )
            .unwrap();
        let db = Db::open(&path).unwrap();
        let rows: Vec<(String, String, Option<i64>, Option<String>)> = db
            .conn
            .prepare("SELECT id, kind, deleted_at, recurring_id FROM plan_blocks ORDER BY id")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert_eq!(
            rows,
            vec![
                ("b".into(), "deep".into(), None, None),
                ("c".into(), "admin".into(), Some(9), None),
            ]
        );
        db.conn
            .execute(
                "INSERT INTO plan_blocks
                   (id, created_at, updated_at, deleted_at, revision_id, key, kind, title,
                    start_min, end_min, recurring_id)
                 VALUES ('d', 1, 1, NULL, 'r', 'k3', 'commitment', 'TA', 840, 960, NULL)",
                [],
            )
            .unwrap();
        let fk: i64 = db
            .conn
            .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(fk, 0);
    }

    #[test]
    fn new_databases_need_no_backup() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("deepwork.db");
        Db::open(&path).unwrap();
        Db::open(&path).unwrap();
        assert!(backups(&path).is_empty());
    }

    #[test]
    fn data_from_a_newer_version_is_refused_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("deepwork.db");
        Db::open(&path).unwrap();
        let future = MIGRATIONS.len() as i64 + 1;
        Connection::open(&path)
            .unwrap()
            .pragma_update(None, "user_version", future)
            .unwrap();
        let err = Db::open(&path).err().unwrap().to_string();
        assert!(err.contains("newer version"), "{err}");
        let v: i64 = Connection::open(&path)
            .unwrap()
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(v, future);
    }

    #[test]
    fn old_migration_backups_are_pruned() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("deepwork.db");
        let b = dir.path().join("backups");
        std::fs::create_dir_all(&b).unwrap();
        for i in 0..12 {
            std::fs::write(b.join(format!("before-migration-{i:04}-v1-to-v2.db")), "").unwrap();
        }
        std::fs::write(b.join("before-import-x.db"), "").unwrap();
        old_database(&path, 2);
        Db::open(&path).unwrap();
        let left = backups(&path);
        assert_eq!(
            left.len(),
            KEEP_MIGRATION_BACKUPS + 1,
            "import backups are left alone"
        );
        assert!(!b.join("before-migration-0000-v1-to-v2.db").exists());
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
