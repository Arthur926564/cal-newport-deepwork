//! Your data, never locked in: lossless JSON export/import and per-table CSV export.

use std::path::Path;

use serde_json::{json, Map, Value};

use crate::db::Db;
use crate::repo::bulk;
use crate::{Error, Result};

pub const FORMAT: &str = "cloister-export";
/// What exports said before the app was renamed (D26); they still import.
const LEGACY_FORMATS: [&str; 1] = ["deepwork-export"];

pub fn schema_version(db: &Db) -> Result<i64> {
    Ok(db
        .conn()
        .query_row("PRAGMA user_version", [], |r| r.get(0))?)
}

/// Every table and every row (including soft-deleted ones), as one JSON document.
pub fn export_json(db: &Db, exported_at: i64) -> Result<Value> {
    let conn = db.conn();
    let mut tables = Map::new();
    for t in bulk::tables(conn)? {
        let (cols, rows) = bulk::rows(conn, &t)?;
        let rows: Vec<Value> = rows
            .into_iter()
            .map(|r| Value::Object(cols.iter().cloned().zip(r).collect()))
            .collect();
        tables.insert(t, Value::Array(rows));
    }
    Ok(json!({
        "format": FORMAT,
        "schemaVersion": schema_version(db)?,
        "exportedAt": exported_at,
        "app": concat!("cloister ", env!("CARGO_PKG_VERSION")),
        "tables": tables,
    }))
}

/// Replace all data with an export. Returns the number of rows imported.
pub fn import_json(db: &mut Db, doc: &Value) -> Result<usize> {
    let format = doc.get("format").and_then(Value::as_str);
    if !format.is_some_and(|f| f == FORMAT || LEGACY_FORMATS.contains(&f)) {
        return Err(Error::invalid("This is not a Cloister export file."));
    }
    let version = doc
        .get("schemaVersion")
        .and_then(Value::as_i64)
        .ok_or_else(|| Error::invalid("The export file has no schema version."))?;
    let current = schema_version(db)?;
    if version > current {
        return Err(Error::invalid(
            "This export comes from a newer version of Cloister. Update the app first.",
        ));
    }
    let tables = doc
        .get("tables")
        .and_then(Value::as_object)
        .ok_or_else(|| Error::invalid("The export file has no tables."))?;
    // Older exports load into the current schema; columns they lack take their defaults.
    db.transaction(|conn| bulk::replace_all(conn, tables))
}

/// A consistent copy of the whole database at `path` (SQLite `VACUUM INTO`).
pub fn backup(db: &Db, path: &Path) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| Error::invalid(e.to_string()))?;
    }
    db.conn()
        .execute("VACUUM INTO ?1", [path.display().to_string()])?;
    Ok(())
}

fn csv_field(v: &Value) -> String {
    let s = match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s
    }
}

/// One CSV file per table into `dir` (created). Returns the files written.
pub fn export_csv(db: &Db, dir: &Path) -> Result<Vec<String>> {
    std::fs::create_dir_all(dir).map_err(|e| Error::invalid(e.to_string()))?;
    let conn = db.conn();
    let mut written = Vec::new();
    for t in bulk::tables(conn)? {
        let (cols, rows) = bulk::rows(conn, &t)?;
        let mut out = cols.join(",");
        out.push('\n');
        for r in rows {
            out.push_str(&r.iter().map(csv_field).collect::<Vec<_>>().join(","));
            out.push('\n');
        }
        let path = dir.join(format!("{t}.csv"));
        std::fs::write(&path, out).map_err(|e| Error::invalid(e.to_string()))?;
        written.push(path.display().to_string());
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use chrono::Utc;

    use super::*;
    use crate::blocking::{self, EntryKind};
    use crate::planner::{self, recurring, BlockKind, Draft};
    use crate::sessions::{self, NewSession, SessionLog};
    use crate::{review, scoreboard, settings, shutdown};

    const T: i64 = 1_796_464_800_000;

    /// A database with rows in every table, soft-deleted ones included.
    fn populated() -> Db {
        let mut db = Db::open_in_memory().unwrap();
        let s = settings::Settings {
            day_start_hour: 5,
            ..Default::default()
        };
        settings::save(&mut db, &s, T).unwrap();
        planner::save(
            &mut db,
            "2026-12-05",
            vec![Draft {
                id: None,
                key: None,
                kind: BlockKind::Deep,
                title: "Write, \"quoted\"\nline".into(),
                start_min: 600,
                end_min: 660,
                recurring_id: None,
                event_id: None,
            }],
            T,
            &Utc,
        )
        .unwrap();
        planner::replan(&mut db, T + 60_000, &Utc).unwrap();
        let ta = Draft {
            id: None,
            key: None,
            kind: BlockKind::Commitment,
            title: "TA CS-200".into(),
            start_min: 855,
            end_min: 960,
            recurring_id: None,
            event_id: None,
        };
        planner::save(&mut db, "2026-12-08", vec![ta], T, &Utc).unwrap();
        let ta_id = planner::load(&db, Some("2026-12-08"), None, T, &Utc)
            .unwrap()
            .blocks[0]
            .id
            .clone();
        let weekly = recurring::Repeat {
            weekdays: vec![2],
            ends_on: Some("2026-12-22".into()),
        };
        recurring::create(&mut db, "2026-12-08", &ta_id, weekly, T, &Utc).unwrap();
        let timetable = "BEGIN:VCALENDAR\r\nX-WR-CALNAME:Autumn\r\nBEGIN:VEVENT\r\nUID:algo\r\n\
            DTSTART:20261207T091500\r\nDTEND:20261207T110000\r\nRRULE:FREQ=WEEKLY;COUNT=2\r\n\
            SUMMARY:Algorithms\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        crate::calendar::import(&mut db, timetable, "autumn.ics", None, T, &Utc).unwrap();
        planner::load(&db, Some("2026-12-07"), None, T, &Utc).unwrap();
        let id = sessions::start(
            &mut db,
            NewSession {
                intention: "Ünïcödé ✓".into(),
                planned_minutes: 50,
                ..Default::default()
            },
            T,
            &Utc,
        )
        .unwrap()
        .session
        .meta
        .id;
        sessions::record_distraction(&mut db, "chat", T + 1000, &Utc).unwrap();
        sessions::pause(&mut db, T + 2000).unwrap();
        sessions::resume(&mut db, T + 3000).unwrap();
        sessions::end(&mut db, false, T + 600_000).unwrap();
        sessions::log(
            &mut db,
            &id,
            SessionLog {
                minutes: 9,
                quality: 5,
                accomplished: "a,b".into(),
                distraction_notes: String::new(),
            },
            T + 600_000,
        )
        .unwrap();
        scoreboard::set_goal(&mut db, "Ship it", T, &Utc).unwrap();
        scoreboard::set_target(&mut db, 720, None, T, &Utc).unwrap();
        let st = shutdown::state(&mut db, T, &Utc).unwrap();
        shutdown::set_checked(&mut db, &st.items[0].meta.id, true, T, &Utc).unwrap();
        shutdown::complete(&mut db, T + 1, &Utc).unwrap();
        review::save(
            &mut db,
            review::ReviewInput {
                week_start: "2026-11-30".into(),
                went_well: "x".into(),
                to_change: "y".into(),
                next_target_minutes: Some(600),
            },
            true,
            T,
            &Utc,
        )
        .unwrap();
        let e = blocking::add(&mut db, EntryKind::Site, "reddit.com", T).unwrap();
        blocking::remove(&mut db, &e.meta.id, T + 5).unwrap();
        blocking::add(&mut db, EntryKind::App, "discord", T).unwrap();
        db
    }

    #[test]
    fn every_table_has_rows_in_the_fixture() {
        let db = populated();
        for t in bulk::tables(db.conn()).unwrap() {
            assert!(
                !bulk::rows(db.conn(), &t).unwrap().1.is_empty(),
                "{t} is empty"
            );
        }
    }

    #[test]
    fn export_wipe_import_export_is_identical() {
        let db = populated();
        let first = export_json(&db, 1).unwrap();
        // Through text, as a file would go.
        let text = serde_json::to_string_pretty(&first).unwrap();
        let mut fresh = Db::open_in_memory().unwrap();
        // The fresh database already has rows of its own (defaults) that must disappear.
        shutdown::state(&mut fresh, T, &Utc).unwrap();
        let n = import_json(&mut fresh, &serde_json::from_str(&text).unwrap()).unwrap();
        assert!(n > 15);
        assert_eq!(export_json(&fresh, 1).unwrap(), first);
        // And the app still works on the imported data.
        assert_eq!(settings::load(fresh.conn()).unwrap().day_start_hour, 5);
        assert_eq!(
            scoreboard::load(&fresh, T, &Utc)
                .unwrap()
                .goal
                .unwrap()
                .statement,
            "Ship it"
        );
    }

    #[test]
    fn exports_from_before_the_rename_still_import() {
        let db = populated();
        let mut old = export_json(&db, 1).unwrap();
        old["format"] = json!("deepwork-export");
        old["app"] = json!("deepwork 0.1.0");
        let mut fresh = Db::open_in_memory().unwrap();
        import_json(&mut fresh, &old).unwrap();
        assert_eq!(
            export_json(&fresh, 1).unwrap(),
            export_json(&db, 1).unwrap()
        );
    }

    #[test]
    fn bad_files_are_refused_and_change_nothing() {
        let db = populated();
        let good = export_json(&db, 1).unwrap();
        let mut target = populated();
        let before = export_json(&target, 1).unwrap();
        let mut newer = good.clone();
        newer["schemaVersion"] = json!(999);
        let mut unknown = good.clone();
        unknown["tables"]["sessions"][0]["evil"] = json!(1);
        let mut broken = good.clone();
        broken["tables"]["sessions"][0]["intention"] = Value::Null;
        for doc in [
            json!({}),
            json!({"format": "other"}),
            newer,
            unknown,
            broken,
        ] {
            assert!(import_json(&mut target, &doc).is_err());
        }
        assert_eq!(export_json(&target, 1).unwrap(), before, "rolled back");
    }

    #[test]
    fn backup_is_a_complete_database() {
        let db = populated();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("b/backup.db");
        backup(&db, &path).unwrap();
        let copy = Db::open(&path).unwrap();
        assert_eq!(export_json(&copy, 1).unwrap(), export_json(&db, 1).unwrap());
    }

    #[test]
    fn csv_quotes_what_needs_quoting() {
        let db = populated();
        let dir = tempfile::tempdir().unwrap();
        let files = export_csv(&db, dir.path()).unwrap();
        assert_eq!(files.len(), bulk::tables(db.conn()).unwrap().len());
        let blocks = std::fs::read_to_string(dir.path().join("plan_blocks.csv")).unwrap();
        assert!(blocks.starts_with(
            "id,created_at,updated_at,deleted_at,revision_id,key,kind,title,start_min,end_min,recurring_id,event_id\n"
        ));
        assert!(blocks.contains("\"Write, \"\"quoted\"\"\nline\""));
        let sessions = std::fs::read_to_string(dir.path().join("sessions.csv")).unwrap();
        assert!(sessions.contains("Ünïcödé ✓"));
    }
}
