//! Timetables imported from .ics files (D29): one file in, its lectures become commitments.
//!
//! Each occurrence is a dated row (`calendar_events`), copied into a day when that day is
//! planned (`planner::events`). Updating from a newer file changes rows from today on, matched
//! to the old ones (see `diff`); planned days follow where you haven't changed the copy. The
//! past never changes. No network: you import a file.

pub mod ics;

use std::collections::{BTreeMap, HashMap};

use chrono::{Datelike, Days, NaiveDate, TimeZone};
use rusqlite::Connection;
use serde::Serialize;
use ts_rs::TS;

use crate::db::Db;
use crate::planner::events::{self, day_begins, format, place, plan_day, Event};
use crate::planner::{clock, Window};
use crate::repo::{self, entity, Meta};
use crate::{Error, Result};

/// The largest file read (a term's timetable is tens of kilobytes).
pub const MAX_FILE_BYTES: usize = 5 * 1024 * 1024;
/// How far ahead a series with no end is added.
const HORIZON_DAYS: u64 = 365;

entity! {
    pub struct CalendarRow in "calendars" {
        pub name: String,
        pub file_name: String,
        pub imported_at: i64,
    }
}

entity! {
    pub struct EventRow in "calendar_events" {
        pub calendar_id: String,
        pub uid: String,
        pub occurrence: String,
        pub local_start: String,
        pub local_end: String,
        pub title: String,
    }
}

/// An imported calendar, as Settings lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Calendar {
    pub id: String,
    pub name: String,
    pub file_name: String,
    pub imported_at: i64,
    /// Events from today on.
    pub upcoming: i64,
}

/// Lectures that share a weekday, a time and a title: "Mon 09:15–11:00 Algorithms ×13".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Group {
    /// ISO weekday of the plan day, 1 = Monday.
    pub weekday: u8,
    /// Minutes from the plan day's midnight (past 1440 after midnight).
    pub start_min: i64,
    pub end_min: i64,
    pub title: String,
    pub count: i64,
}

/// What a file leaves out, by reason.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Skipped {
    pub all_day: u32,
    pub cancelled: u32,
    /// No end, or under a minute.
    pub no_length: u32,
    /// Running past the end of your day (the day-start hour).
    pub too_long: u32,
    /// Unreadable dates or repeat rules.
    pub unreadable: u32,
}

/// What an update changes from today on.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Change {
    pub added: i64,
    pub removed: i64,
    /// Moved, or renamed.
    pub changed: i64,
}

/// What importing a file would do, before anything is written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Preview {
    pub name: String,
    /// Events from today on, in your day.
    pub total: i64,
    pub groups: Vec<Group>,
    pub skipped: Skipped,
    pub warnings: Vec<String>,
    /// For an update: what changes. `None` for a new calendar.
    pub change: Option<Change>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ImportResult {
    pub calendar: Calendar,
    pub change: Change,
}

/// An occurrence on either side of a diff. `id` is set for stored ones.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Ev {
    id: Option<String>,
    uid: String,
    occurrence: String,
    start: chrono::NaiveDateTime,
    end: chrono::NaiveDateTime,
    title: String,
}

impl Ev {
    fn from_row(r: EventRow) -> Option<Self> {
        Some(Self {
            start: events::parse(&r.local_start)?,
            end: events::parse(&r.local_end)?,
            id: Some(r.meta.id),
            uid: r.uid,
            occurrence: r.occurrence,
            title: r.title,
        })
    }

    fn from_occurrence(o: ics::Occurrence) -> Self {
        Self {
            id: None,
            uid: o.uid,
            occurrence: o.occurrence,
            start: o.start,
            end: o.end,
            title: o.title,
        }
    }

    /// What you would see change: the time or the title.
    fn looks_like(&self, other: &Ev) -> bool {
        (self.start, self.end, &self.title) == (other.start, other.end, &other.title)
    }

    fn event(&self, id: &str) -> Event {
        Event {
            id: id.to_owned(),
            start: self.start,
            end: self.end,
            title: self.title.clone(),
        }
    }
}

type Pair = (Option<Ev>, Option<Ev>);

/// Match stored occurrences (from today on) to the file's, one to one, in three passes:
/// the same (UID, occurrence); then the same UID on the same plan day (a series moved to
/// another hour gets new occurrence keys); then the same title on the same plan day (some
/// exporters make new UIDs each time). A pass pairs only when the match is unambiguous.
/// Leftovers are removals and additions. Pairs that changed nothing are left out.
fn diff(stored: Vec<Ev>, parsed: Vec<Ev>, window: Window) -> Vec<Pair> {
    let mut old: Vec<Option<Ev>> = stored.into_iter().map(Some).collect();
    let mut new: Vec<Option<Ev>> = parsed.into_iter().map(Some).collect();
    let mut pairs: Vec<(Ev, Ev)> = Vec::new();

    let key_exact = |e: &Ev| format!("{}\u{1}{}", e.uid, e.occurrence);
    let key_uid_day = |e: &Ev| format!("{}\u{1}{}", e.uid, plan_day(e.start, window));
    let key_title_day = |e: &Ev| format!("{}\u{1}{}", e.title, plan_day(e.start, window));
    let passes: [&dyn Fn(&Ev) -> String; 3] = [&key_exact, &key_uid_day, &key_title_day];
    for key in passes {
        let mut by_key: HashMap<String, (Vec<usize>, Vec<usize>)> = HashMap::new();
        for (i, e) in old.iter().enumerate() {
            if let Some(e) = e {
                by_key.entry(key(e)).or_default().0.push(i);
            }
        }
        for (j, e) in new.iter().enumerate() {
            if let Some(e) = e {
                by_key.entry(key(e)).or_default().1.push(j);
            }
        }
        let mut matched: Vec<(usize, usize)> = by_key
            .into_values()
            .filter_map(|(o, n)| match (o.as_slice(), n.as_slice()) {
                ([i], [j]) => Some((*i, *j)),
                _ => None,
            })
            .collect();
        matched.sort_unstable();
        for (i, j) in matched {
            if let (Some(o), Some(n)) = (old[i].take(), new[j].take()) {
                pairs.push((o, n));
            }
        }
    }

    let mut out: Vec<Pair> = Vec::new();
    for (o, mut n) in pairs {
        n.id.clone_from(&o.id);
        if o != n {
            out.push((Some(o), Some(n)));
        }
    }
    out.extend(old.into_iter().flatten().map(|o| (Some(o), None)));
    out.extend(new.into_iter().flatten().map(|n| (None, Some(n))));
    out
}

fn count(pairs: &[Pair]) -> Change {
    let mut c = Change::default();
    for p in pairs {
        match p {
            (None, Some(_)) => c.added += 1,
            (Some(_), None) => c.removed += 1,
            (Some(o), Some(n)) if !o.looks_like(n) => c.changed += 1,
            _ => {}
        }
    }
    c
}

/// The file's occurrences from the start of today's plan day for a year, in your day.
struct Read {
    name: Option<String>,
    events: Vec<Ev>,
    skipped: Skipped,
    warnings: Vec<String>,
}

fn read<Tz: TimeZone>(text: &str, today: NaiveDate, window: Window, tz: &Tz) -> Result<Read> {
    if text.len() > MAX_FILE_BYTES {
        return Err(Error::invalid("This file is too large to be a timetable."));
    }
    let from = day_begins(today, window);
    let to = day_begins(today + Days::new(HORIZON_DAYS), window);
    let parsed = ics::parse(text, tz, from, to).map_err(|e| match e {
        ics::ParseError::NotACalendar => {
            Error::invalid("This file isn't a calendar Cloister can read (.ics).")
        }
        ics::ParseError::TooLarge => Error::invalid(format!(
            "This calendar has more than {} events in the coming year: too many to import.",
            ics::MAX_OCCURRENCES
        )),
    })?;
    let mut skipped = Skipped {
        all_day: parsed.skipped.all_day,
        cancelled: parsed.skipped.cancelled,
        no_length: parsed.skipped.no_length,
        too_long: 0,
        unreadable: parsed.skipped.unreadable,
    };
    let mut events = Vec::new();
    for o in parsed.occurrences {
        if place(o.start, o.end, window).is_some() {
            events.push(Ev::from_occurrence(o));
        } else {
            skipped.too_long += 1;
        }
    }
    Ok(Read {
        name: parsed.name,
        events,
        skipped,
        warnings: parsed.warnings,
    })
}

fn groups(events: &[Ev], window: Window) -> Vec<Group> {
    let mut by: BTreeMap<(u8, i64, i64, String), i64> = BTreeMap::new();
    for e in events {
        if let Some((day, start_min, end_min)) = place(e.start, e.end, window) {
            let weekday = day.weekday().number_from_monday() as u8;
            *by.entry((weekday, start_min, end_min, e.title.clone()))
                .or_default() += 1;
        }
    }
    by.into_iter()
        .map(|((weekday, start_min, end_min, title), count)| Group {
            weekday,
            start_min,
            end_min,
            title,
            count,
        })
        .collect()
}

fn file_stem(file_name: &str) -> String {
    let stem = file_name.trim();
    let stem = stem
        .strip_suffix(".ics")
        .or_else(|| stem.strip_suffix(".ICS"))
        .unwrap_or(stem);
    if stem.is_empty() {
        "Timetable".to_owned()
    } else {
        stem.to_owned()
    }
}

fn calendar_row(conn: &Connection, id: &str) -> Result<CalendarRow> {
    repo::get::<CalendarRow>(conn, id)
}

/// A calendar's stored events from the start of today's plan day on.
fn stored(
    conn: &Connection,
    calendar_id: &str,
    today: NaiveDate,
    window: Window,
) -> Result<Vec<Ev>> {
    let from = format(day_begins(today, window));
    Ok(repo::find::<EventRow>(
        conn,
        "calendar_id = ?1 AND local_start >= ?2 ORDER BY local_start, id",
        &[&calendar_id, &from],
    )?
    .into_iter()
    .filter_map(Ev::from_row)
    .collect())
}

fn upcoming(conn: &Connection, calendar_id: &str, today: NaiveDate, window: Window) -> Result<i64> {
    let from = format(day_begins(today, window));
    Ok(conn.query_row(
        "SELECT count(*) FROM calendar_events
         WHERE deleted_at IS NULL AND calendar_id = ?1 AND local_start >= ?2",
        [calendar_id, &from],
        |r| r.get(0),
    )?)
}

fn shown(
    conn: &Connection,
    row: CalendarRow,
    today: NaiveDate,
    window: Window,
) -> Result<Calendar> {
    Ok(Calendar {
        upcoming: upcoming(conn, &row.meta.id, today, window)?,
        id: row.meta.id,
        name: row.name,
        file_name: row.file_name,
        imported_at: row.imported_at,
    })
}

/// Imported calendars, oldest first.
pub fn list<Tz: TimeZone>(db: &Db, now: i64, tz: &Tz) -> Result<Vec<Calendar>> {
    let conn = db.conn();
    let c = clock(conn, now, tz)?;
    repo::find::<CalendarRow>(conn, "1 ORDER BY created_at, id", &[])?
        .into_iter()
        .map(|row| shown(conn, row, c.today, c.window))
        .collect()
}

/// What importing `text` would do: as a new calendar, or (with `calendar_id`) as an update
/// of one. Writes nothing.
pub fn preview<Tz: TimeZone>(
    db: &Db,
    text: &str,
    file_name: &str,
    calendar_id: Option<&str>,
    now: i64,
    tz: &Tz,
) -> Result<Preview> {
    let conn = db.conn();
    let c = clock(conn, now, tz)?;
    let read = read(text, c.today, c.window, tz)?;
    let (name, change) = match calendar_id {
        None => (
            read.name.clone().unwrap_or_else(|| file_stem(file_name)),
            None,
        ),
        Some(id) => {
            let row = calendar_row(conn, id)?;
            let old = stored(conn, id, c.today, c.window)?;
            let pairs = diff(old, read.events.clone(), c.window);
            (read.name.clone().unwrap_or(row.name), Some(count(&pairs)))
        }
    };
    Ok(Preview {
        name,
        total: read.events.len() as i64,
        groups: groups(&read.events, c.window),
        skipped: read.skipped,
        warnings: read.warnings,
        change,
    })
}

/// Import `text` as a new calendar, or (with `calendar_id`) update one from it: from today
/// on, matched occurrences change in place, missing ones go, new ones come. Planned days
/// follow (see `planner::events::sync`). One transaction.
pub fn import<Tz: TimeZone>(
    db: &mut Db,
    text: &str,
    file_name: &str,
    calendar_id: Option<&str>,
    now: i64,
    tz: &Tz,
) -> Result<ImportResult> {
    db.transaction(|conn| {
        let c = clock(conn, now, tz)?;
        let read = read(text, c.today, c.window, tz)?;
        let mut row = match calendar_id {
            Some(id) => {
                let mut row = calendar_row(conn, id)?;
                if let Some(n) = &read.name {
                    row.name.clone_from(n);
                }
                row.file_name = file_name.to_owned();
                row.imported_at = now;
                repo::update(conn, &mut row, now)?;
                row
            }
            None => {
                let row = CalendarRow {
                    meta: Meta::new(now),
                    name: read.name.clone().unwrap_or_else(|| file_stem(file_name)),
                    file_name: file_name.to_owned(),
                    imported_at: now,
                };
                repo::insert(conn, &row)?;
                row
            }
        };
        let old = match calendar_id {
            Some(id) => stored(conn, id, c.today, c.window)?,
            None => Vec::new(),
        };
        let pairs = diff(old, read.events, c.window);
        let change = count(&pairs);
        let mut changes = Vec::new();
        for (o, n) in pairs {
            match (o, n) {
                (None, Some(n)) => {
                    let ev = EventRow {
                        meta: Meta::new(now),
                        calendar_id: row.meta.id.clone(),
                        uid: n.uid.clone(),
                        occurrence: n.occurrence.clone(),
                        local_start: format(n.start),
                        local_end: format(n.end),
                        title: n.title.clone(),
                    };
                    repo::insert(conn, &ev)?;
                    changes.push((None, Some(n.event(&ev.meta.id))));
                }
                (Some(o), None) => {
                    let id = o.id.clone().unwrap_or_default();
                    repo::soft_delete::<EventRow>(conn, &id, now)?;
                    changes.push((Some(o.event(&id)), None));
                }
                (Some(o), Some(n)) => {
                    let id = o.id.clone().unwrap_or_default();
                    let mut ev: EventRow = repo::get(conn, &id)?;
                    ev.uid.clone_from(&n.uid);
                    ev.occurrence.clone_from(&n.occurrence);
                    ev.local_start = format(n.start);
                    ev.local_end = format(n.end);
                    ev.title.clone_from(&n.title);
                    repo::update(conn, &mut ev, now)?;
                    if !o.looks_like(&n) {
                        changes.push((Some(o.event(&id)), Some(n.event(&id))));
                    }
                }
                (None, None) => {}
            }
        }
        events::sync(conn, &changes, &c, now)?;
        // Events the file dropped: the copies you kept become ordinary blocks.
        for (old, new) in &changes {
            if let (Some(e), None) = (old, new) {
                events::unlink(conn, &e.id, now)?;
            }
        }
        row.imported_at = now;
        Ok(ImportResult {
            calendar: shown(conn, row, c.today, c.window)?,
            change,
        })
    })
}

/// Remove a calendar from today on: its upcoming events go, and so do their copies in planned
/// days that you haven't changed and that haven't started. The past stays.
pub fn remove<Tz: TimeZone>(db: &mut Db, calendar_id: &str, now: i64, tz: &Tz) -> Result<()> {
    db.transaction(|conn| {
        let c = clock(conn, now, tz)?;
        calendar_row(conn, calendar_id)?;
        let mut changes = Vec::new();
        for o in stored(conn, calendar_id, c.today, c.window)? {
            let id = o.id.clone().unwrap_or_default();
            repo::soft_delete::<EventRow>(conn, &id, now)?;
            changes.push((Some(o.event(&id)), None));
        }
        events::sync(conn, &changes, &c, now)?;
        for (old, _) in &changes {
            if let Some(e) = old {
                events::unlink(conn, &e.id, now)?;
            }
        }
        repo::soft_delete::<CalendarRow>(conn, calendar_id, now)
    })
}

#[cfg(test)]
mod tests;
