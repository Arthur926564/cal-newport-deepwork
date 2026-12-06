//! Shutdown ritual: an editable checklist, ticked each day, ending with "Shutdown complete".
//! After that, the app is calm until the next day begins (`day_start_hour`).

use chrono::TimeZone;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::db::Db;
use crate::planner::{self, BlockKind};
use crate::repo::{self, entity, Meta};
use crate::scoreboard::context;
use crate::{Error, Result};

pub const DEFAULT_ITEMS: &[&str] = &[
    "Check email and messages one last time",
    "Capture loose tasks into your task list",
    "Look over the task list for the coming days",
    "Review tomorrow's plan",
    "Say the shutdown phrase",
];

entity! {
    #[ts(export)]
    pub struct ShutdownItem in "shutdown_items" {
        pub position: i64,
        pub text: String,
    }
}

entity! {
    #[ts(export)]
    pub struct Shutdown in "shutdowns" {
        pub local_date: String,
        /// JSON array of ticked item ids.
        pub checked: String,
        pub completed_at: Option<i64>,
        pub reopened_at: Option<i64>,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ItemText {
    #[ts(optional)]
    pub id: Option<String>,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TomorrowBlock {
    pub title: String,
    pub kind: BlockKind,
    pub start_min: i64,
    pub end_min: i64,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ShutdownState {
    pub date: String,
    pub items: Vec<ShutdownItem>,
    pub checked: Vec<String>,
    /// Shutdown completed today and not reopened: show the calm state.
    pub done: bool,
    pub completed_at: Option<i64>,
    pub tomorrow_date: String,
    pub tomorrow: Vec<TomorrowBlock>,
}

/// The checklist; the defaults are written the first time it is ever read.
fn items(conn: &Connection, now: i64) -> Result<Vec<ShutdownItem>> {
    let ever: i64 = conn.query_row("SELECT count(*) FROM shutdown_items", [], |r| r.get(0))?;
    if ever == 0 {
        for (i, text) in DEFAULT_ITEMS.iter().enumerate() {
            repo::insert(
                conn,
                &ShutdownItem {
                    meta: Meta::new(now),
                    position: i as i64,
                    text: (*text).to_owned(),
                },
            )?;
        }
    }
    repo::find(conn, "1 ORDER BY position, created_at", &[])
}

fn today_row(conn: &Connection, date: &str) -> Result<Option<Shutdown>> {
    repo::find_one(conn, "local_date = ?1", &[&date])
}

fn checked_ids(row: Option<&Shutdown>) -> Vec<String> {
    row.and_then(|r| serde_json::from_str(&r.checked).ok())
        .unwrap_or_default()
}

pub fn state<Tz: TimeZone>(db: &mut Db, now: i64, tz: &Tz) -> Result<ShutdownState> {
    let (date, tomorrow_date, items, row) = db.transaction(|conn| {
        let today = context(conn, now, tz)?.today;
        let date = today.to_string();
        let tomorrow = (today + chrono::Days::new(1)).to_string();
        Ok((
            date.clone(),
            tomorrow,
            items(conn, now)?,
            today_row(conn, &date)?,
        ))
    })?;
    let plan = planner::load(db, Some(&tomorrow_date), None, now, tz)?;
    let live: Vec<String> = items.iter().map(|i| i.meta.id.clone()).collect();
    Ok(ShutdownState {
        checked: checked_ids(row.as_ref())
            .into_iter()
            .filter(|id| live.contains(id))
            .collect(),
        done: row
            .as_ref()
            .is_some_and(|r| r.completed_at.is_some() && r.reopened_at.is_none()),
        completed_at: row.as_ref().and_then(|r| r.completed_at),
        items,
        date,
        tomorrow: plan
            .blocks
            .into_iter()
            .map(|b| TomorrowBlock {
                title: b.title,
                kind: b.kind,
                start_min: b.start_min,
                end_min: b.end_min,
            })
            .collect(),
        tomorrow_date,
    })
}

fn upsert_today<Tz: TimeZone>(
    conn: &Connection,
    now: i64,
    tz: &Tz,
    change: impl FnOnce(&mut Shutdown),
) -> Result<()> {
    let date = context(conn, now, tz)?.today.to_string();
    match today_row(conn, &date)? {
        Some(mut row) => {
            change(&mut row);
            repo::update(conn, &mut row, now)
        }
        None => {
            let mut row = Shutdown {
                meta: Meta::new(now),
                local_date: date,
                checked: "[]".into(),
                completed_at: None,
                reopened_at: None,
            };
            change(&mut row);
            repo::insert(conn, &row)
        }
    }
}

pub fn set_checked<Tz: TimeZone>(
    db: &mut Db,
    item_id: &str,
    checked: bool,
    now: i64,
    tz: &Tz,
) -> Result<()> {
    db.transaction(|conn| {
        repo::get::<ShutdownItem>(conn, item_id)?;
        upsert_today(conn, now, tz, |row| {
            let mut ids = checked_ids(Some(row));
            ids.retain(|id| id != item_id);
            if checked {
                ids.push(item_id.to_owned());
            }
            row.checked = serde_json::to_string(&ids).unwrap_or_else(|_| "[]".into());
        })
    })
}

/// Record the end of the workday. Unticked items are allowed: the ritual is yours to keep.
pub fn complete<Tz: TimeZone>(db: &mut Db, now: i64, tz: &Tz) -> Result<()> {
    db.transaction(|conn| {
        let open: i64 = conn.query_row(
            "SELECT count(*) FROM sessions WHERE ended_at IS NULL AND deleted_at IS NULL",
            [],
            |r| r.get(0),
        )?;
        if open > 0 {
            return Err(Error::conflict("End your session before shutting down."));
        }
        upsert_today(conn, now, tz, |row| {
            row.completed_at = Some(now);
            row.reopened_at = None;
        })
    })
}

/// Leave the calm state. The completed shutdown is kept, marked as reopened.
pub fn reopen<Tz: TimeZone>(db: &mut Db, now: i64, tz: &Tz) -> Result<()> {
    db.transaction(|conn| {
        let date = context(conn, now, tz)?.today.to_string();
        let mut row = today_row(conn, &date)?
            .filter(|r| r.completed_at.is_some())
            .ok_or_else(|| Error::conflict("The workday has not been shut down."))?;
        row.reopened_at = Some(now);
        repo::update(conn, &mut row, now)
    })
}

/// Replace the checklist with `texts`, in order. Existing ids keep their ticks.
pub fn set_items(db: &mut Db, texts: Vec<ItemText>, now: i64) -> Result<Vec<ShutdownItem>> {
    db.transaction(|conn| {
        let existing = items(conn, now)?;
        let mut keep = Vec::new();
        for (i, item) in texts.iter().enumerate() {
            let text = item.text.trim().to_owned();
            if text.is_empty() {
                continue;
            }
            match item
                .id
                .as_ref()
                .and_then(|id| existing.iter().find(|e| &e.meta.id == id))
            {
                Some(e) => {
                    let mut e = e.clone();
                    if e.text != text || e.position != i as i64 {
                        e.text = text;
                        e.position = i as i64;
                        repo::update(conn, &mut e, now)?;
                    }
                    keep.push(e.meta.id);
                }
                None => {
                    let e = ShutdownItem {
                        meta: Meta::new(now),
                        position: i as i64,
                        text,
                    };
                    repo::insert(conn, &e)?;
                    keep.push(e.meta.id);
                }
            }
        }
        for e in &existing {
            if !keep.contains(&e.meta.id) {
                repo::soft_delete::<ShutdownItem>(conn, &e.meta.id, now)?;
            }
        }
        repo::find(conn, "1 ORDER BY position, created_at", &[])
    })
}

pub fn done_today(conn: &Connection, date: &str) -> Result<bool> {
    Ok(today_row(conn, date)?.is_some_and(|r| r.completed_at.is_some()))
}

#[cfg(test)]
mod tests {
    use chrono::Utc;

    use super::*;

    /// 2026-12-05 18:00 UTC.
    const EVENING: i64 = 1_796_493_600_000;
    const HOUR: i64 = 3_600_000;

    #[test]
    fn defaults_tick_complete_and_calm_until_the_next_day() {
        let mut db = Db::open_in_memory().unwrap();
        let s = state(&mut db, EVENING, &Utc).unwrap();
        assert_eq!(s.items.len(), DEFAULT_ITEMS.len());
        assert!(!s.done);
        set_checked(&mut db, &s.items[0].meta.id, true, EVENING, &Utc).unwrap();
        set_checked(&mut db, &s.items[1].meta.id, true, EVENING, &Utc).unwrap();
        set_checked(&mut db, &s.items[0].meta.id, false, EVENING, &Utc).unwrap();
        assert_eq!(
            state(&mut db, EVENING, &Utc).unwrap().checked,
            vec![s.items[1].meta.id.clone()]
        );

        complete(&mut db, EVENING + HOUR, &Utc).unwrap();
        let s = state(&mut db, EVENING + 2 * HOUR, &Utc).unwrap();
        assert!(s.done);
        assert_eq!(s.completed_at, Some(EVENING + HOUR));
        // 03:00 the next morning is still the same day (day starts at 04:00).
        assert!(state(&mut db, EVENING + 9 * HOUR, &Utc).unwrap().done);
        let morning = state(&mut db, EVENING + 10 * HOUR, &Utc).unwrap();
        assert!(!morning.done);
        assert!(morning.checked.is_empty(), "a fresh checklist each day");
    }

    #[test]
    fn cannot_shut_down_during_a_session() {
        let mut db = Db::open_in_memory().unwrap();
        crate::sessions::start(
            &mut db,
            crate::sessions::NewSession {
                intention: "x".into(),
                planned_minutes: 30,
                ..Default::default()
            },
            EVENING,
            &Utc,
        )
        .unwrap();
        assert!(complete(&mut db, EVENING + 1000, &Utc).is_err());
    }

    #[test]
    fn reopening_keeps_the_record() {
        let mut db = Db::open_in_memory().unwrap();
        assert!(reopen(&mut db, EVENING, &Utc).is_err());
        complete(&mut db, EVENING, &Utc).unwrap();
        reopen(&mut db, EVENING + HOUR, &Utc).unwrap();
        let s = state(&mut db, EVENING + HOUR, &Utc).unwrap();
        assert!(!s.done);
        assert!(done_today(db.conn(), "2026-12-05").unwrap());
        complete(&mut db, EVENING + 2 * HOUR, &Utc).unwrap();
        assert!(state(&mut db, EVENING + 2 * HOUR, &Utc).unwrap().done);
    }

    #[test]
    fn editing_the_checklist() {
        let mut db = Db::open_in_memory().unwrap();
        let s = state(&mut db, EVENING, &Utc).unwrap();
        let first = s.items[0].meta.id.clone();
        set_checked(&mut db, &first, true, EVENING, &Utc).unwrap();
        let items = set_items(
            &mut db,
            vec![
                ItemText {
                    id: None,
                    text: "Water the plants".into(),
                },
                ItemText {
                    id: Some(first.clone()),
                    text: "Inbox zero".into(),
                },
                ItemText {
                    id: None,
                    text: "   ".into(),
                },
            ],
            EVENING,
        )
        .unwrap();
        assert_eq!(
            items.iter().map(|i| i.text.as_str()).collect::<Vec<_>>(),
            ["Water the plants", "Inbox zero"]
        );
        let s = state(&mut db, EVENING, &Utc).unwrap();
        assert_eq!(s.checked, vec![first]);
        // Emptying the list does not bring the defaults back.
        set_items(&mut db, vec![], EVENING).unwrap();
        assert!(state(&mut db, EVENING, &Utc).unwrap().items.is_empty());
    }
}
