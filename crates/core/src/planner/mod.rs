//! Time-block planner with immutable re-plan history.
//!
//! Every day has revisions 1..n. Only the latest is edited. "Re-plan from now" starts a new
//! revision: blocks before now are locked, the block in progress is split, the rest is
//! copied to be redrawn. Past days are read-only.

pub mod events;
pub mod plan;
pub mod recurring;

use chrono::{NaiveDate, TimeZone, Timelike};
use rusqlite::Connection;
use serde::Serialize;
use ts_rs::TS;

use crate::db::Db;
use crate::repo::{self, entity, Meta};
use crate::scoreboard::context;
use crate::sessions::{self, NewSession, OpenSession, Session, SessionStatus};
use crate::time::week_start;
use crate::{settings, Error, Result};
pub use plan::{BlockKind, Draft, Window};

entity! {
    #[ts(export)]
    pub struct Revision in "plan_revisions" {
        pub local_date: String,
        pub number: i64,
        pub replan_from: Option<i64>,
    }
}

entity! {
    pub struct Block in "plan_blocks" {
        pub revision_id: String,
        pub key: String,
        pub kind: BlockKind,
        pub title: String,
        pub start_min: i64,
        pub end_min: i64,
        pub recurring_id: Option<String>,
        pub event_id: Option<String>,
    }
}

impl Block {
    fn draft(&self) -> Draft {
        Draft {
            id: Some(self.meta.id.clone()),
            key: Some(self.key.clone()),
            kind: self.kind,
            title: self.title.clone(),
            start_min: self.start_min,
            end_min: self.end_min,
            recurring_id: self.recurring_id.clone(),
            event_id: self.event_id.clone(),
        }
    }
}

/// Where a block's linked session stands.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BlockSession {
    pub id: String,
    pub status: SessionStatus,
    pub logged_minutes: Option<i64>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PlanBlock {
    pub id: String,
    pub key: String,
    pub kind: BlockKind,
    pub title: String,
    pub start_min: i64,
    pub end_min: i64,
    /// The weekly rule this block was copied from.
    pub recurring_id: Option<String>,
    /// The imported timetable event this block was copied from.
    pub event_id: Option<String>,
    pub locked: bool,
    pub sessions: Vec<BlockSession>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DayPlan {
    pub date: String,
    pub today: String,
    /// Minutes since local midnight of `date`, when `date` is today.
    pub now_min: Option<i64>,
    pub window_start: i64,
    pub window_end: i64,
    pub editable: bool,
    pub can_replan: bool,
    pub revisions: Vec<Revision>,
    /// The revision shown: the latest unless an older one was asked for.
    pub revision_number: i64,
    pub replan_from: Option<i64>,
    pub blocks: Vec<PlanBlock>,
    /// Re-plans on this day and in its week.
    pub replans_day: i64,
    pub replans_week: i64,
}

pub(crate) struct Clock {
    pub today: NaiveDate,
    pub window: Window,
    pub first_day: chrono::Weekday,
    pub now_min: i64,
}

pub(crate) fn clock<Tz: TimeZone>(conn: &Connection, now: i64, tz: &Tz) -> Result<Clock> {
    let ctx = context(conn, now, tz)?;
    let s = settings::load(conn)?;
    let local = chrono::DateTime::from_timestamp_millis(now)
        .unwrap_or_default()
        .with_timezone(tz)
        .naive_local();
    // Past midnight but before the day starts, the clock continues past 24:00.
    let days_after = (local.date() - ctx.today).num_days();
    let now_min = days_after * 1440 + i64::from(local.hour() * 60 + local.minute());
    Ok(Clock {
        today: ctx.today,
        window: Window::for_day_start(s.day_start_hour),
        first_day: ctx.first_day,
        now_min,
    })
}

fn revisions(conn: &Connection, date: &str) -> Result<Vec<Revision>> {
    repo::find(conn, "local_date = ?1 ORDER BY number", &[&date])
}

fn blocks_of(conn: &Connection, revision_id: &str) -> Result<Vec<Block>> {
    repo::find(conn, "revision_id = ?1 ORDER BY start_min", &[&revision_id])
}

fn new_revision(
    conn: &Connection,
    date: &str,
    number: i64,
    from: Option<i64>,
    now: i64,
) -> Result<Revision> {
    let r = Revision {
        meta: Meta::new(now),
        local_date: date.to_owned(),
        number,
        replan_from: from,
    };
    repo::insert(conn, &r)?;
    Ok(r)
}

fn insert_block(conn: &Connection, revision_id: &str, d: &Draft, now: i64) -> Result<Block> {
    let block = Block {
        meta: Meta::new(now),
        revision_id: revision_id.to_owned(),
        key: d
            .key
            .clone()
            .unwrap_or_else(|| uuid::Uuid::now_v7().to_string()),
        kind: d.kind,
        title: d.title.trim().to_owned(),
        start_min: d.start_min,
        end_min: d.end_min,
        recurring_id: d.recurring_id.clone(),
        event_id: d.event_id.clone(),
    };
    repo::insert(conn, &block)?;
    Ok(block)
}

fn count_replans(conn: &Connection, from: &str, to: &str) -> Result<i64> {
    Ok(conn.query_row(
        "SELECT count(*) FROM plan_revisions
         WHERE deleted_at IS NULL AND number > 1 AND local_date BETWEEN ?1 AND ?2",
        [from, to],
        |r| r.get(0),
    )?)
}

fn block_sessions(conn: &Connection, key: &str) -> Result<Vec<BlockSession>> {
    Ok(
        repo::find::<Session>(conn, "plan_block_key = ?1 ORDER BY started_at", &[&key])?
            .into_iter()
            .map(|s| BlockSession {
                id: s.meta.id,
                status: s.status,
                logged_minutes: s.logged_minutes,
            })
            .collect(),
    )
}

fn parse_date(date: &str) -> Result<NaiveDate> {
    date.parse().map_err(|_| Error::invalid("Invalid date."))
}

/// The plan for `date` (default today), showing `revision` (default latest).
pub fn load<Tz: TimeZone>(
    db: &Db,
    date: Option<&str>,
    revision: Option<i64>,
    now: i64,
    tz: &Tz,
) -> Result<DayPlan> {
    let conn = db.conn();
    let c = clock(conn, now, tz)?;
    let day = match date {
        Some(d) => parse_date(d)?,
        None => c.today,
    };
    let date = day.to_string();
    let mut revs = revisions(conn, &date)?;
    if revs.is_empty() && day >= c.today {
        // Opening a day plans it from your weekly rules, once.
        recurring::fill(conn, day, &c, now)?;
        revs = revisions(conn, &date)?;
    }
    let latest = revs.last().map_or(0, |r| r.number);
    let shown = revision.unwrap_or(latest).clamp(0, latest);
    let rev = revs.iter().find(|r| r.number == shown);
    let is_latest = shown == latest;
    let editable = day >= c.today && is_latest;
    let replan_from = rev.and_then(|r| r.replan_from);
    let cutoff = if day < c.today {
        Some(i64::MAX)
    } else {
        replan_from
    };

    let mut blocks = Vec::new();
    if let Some(r) = rev {
        for b in blocks_of(conn, &r.meta.id)? {
            let locked = !editable || plan::is_locked(&b.draft(), cutoff);
            blocks.push(PlanBlock {
                sessions: block_sessions(conn, &b.key)?,
                id: b.meta.id,
                key: b.key,
                kind: b.kind,
                title: b.title,
                start_min: b.start_min,
                end_min: b.end_min,
                recurring_id: b.recurring_id,
                event_id: b.event_id,
                locked,
            });
        }
    }
    let week = week_start(day, c.first_day);
    let week_end = week + chrono::Days::new(6);
    Ok(DayPlan {
        today: c.today.to_string(),
        now_min: (day == c.today).then_some(c.now_min),
        window_start: c.window.start,
        window_end: c.window.end,
        editable,
        can_replan: day == c.today && is_latest && !blocks.is_empty(),
        revision_number: shown,
        replan_from,
        blocks,
        replans_day: (latest - 1).max(0),
        replans_week: count_replans(conn, &week.to_string(), &week_end.to_string())?,
        revisions: revs,
        date,
    })
}

/// Replace the editable blocks of the latest revision with `blocks` (the whole day).
pub fn save<Tz: TimeZone>(
    db: &mut Db,
    date: &str,
    blocks: Vec<Draft>,
    now: i64,
    tz: &Tz,
) -> Result<()> {
    let day = parse_date(date)?;
    db.transaction(|conn| {
        let c = clock(conn, now, tz)?;
        if day < c.today {
            return Err(Error::conflict("Past days cannot be changed."));
        }
        plan::validate(&blocks, c.window).map_err(Error::Invalid)?;
        let revs = revisions(conn, date)?;
        let rev = match revs.last() {
            Some(r) => r.clone(),
            None => new_revision(conn, date, 1, None, now)?,
        };
        let existing = blocks_of(conn, &rev.meta.id)?;
        let (locked, _): (Vec<&Block>, Vec<&Block>) = existing
            .iter()
            .partition(|b| plan::is_locked(&b.draft(), rev.replan_from));
        let locked: Vec<Draft> = locked.iter().map(|b| b.draft()).collect();
        plan::check_locked_unchanged(&locked, &blocks).map_err(Error::Invalid)?;
        let editable: Vec<&Draft> = blocks
            .iter()
            .filter(|d| !locked.iter().any(|l| l.id.is_some() && l.id == d.id))
            .collect();
        plan::validate_edit(
            &editable.iter().map(|d| (*d).clone()).collect::<Vec<_>>(),
            rev.replan_from,
        )
        .map_err(Error::Invalid)?;

        // A block created moments ago may come back without its id but with its key.
        let resolve = |d: &Draft| -> Option<&Block> {
            if let Some(id) = &d.id {
                return existing.iter().find(|b| &b.meta.id == id);
            }
            let key = d.key.as_ref()?;
            let mut same = existing.iter().filter(|b| &b.key == key);
            match (same.next(), same.next()) {
                (Some(b), None) if !blocks.iter().any(|o| o.id.as_ref() == Some(&b.meta.id)) => {
                    Some(b)
                }
                _ => None,
            }
        };
        let kept: Vec<&str> = editable
            .iter()
            .filter_map(|d| resolve(d).map(|b| b.meta.id.as_str()))
            .chain(locked.iter().filter_map(|l| l.id.as_deref()))
            .collect();
        for d in &editable {
            match resolve(d) {
                Some(old) => {
                    let mut b = old.clone();
                    let changed = (b.kind, &b.title, b.start_min, b.end_min)
                        != (d.kind, &d.title.trim().to_owned(), d.start_min, d.end_min);
                    if changed {
                        b.kind = d.kind;
                        b.title = d.title.trim().to_owned();
                        b.start_min = d.start_min;
                        b.end_min = d.end_min;
                        repo::update(conn, &mut b, now)?;
                    }
                }
                None => {
                    if d.id.is_some() {
                        return Err(Error::conflict("The plan changed elsewhere. Reload it."));
                    }
                    // Only rules and imports link blocks to themselves.
                    let fresh = Draft {
                        recurring_id: None,
                        event_id: None,
                        ..(*d).clone()
                    };
                    insert_block(conn, &rev.meta.id, &fresh, now)?;
                }
            }
        }
        for old in &existing {
            if !kept.contains(&old.meta.id.as_str()) {
                repo::soft_delete::<Block>(conn, &old.meta.id, now)?;
            }
        }
        Ok(())
    })
}

/// Add one block to a day's latest plan (used by the weekly review to plan next week).
pub fn add_block<Tz: TimeZone>(
    db: &mut Db,
    date: &str,
    block: Draft,
    now: i64,
    tz: &Tz,
) -> Result<()> {
    let plan = load(db, Some(date), None, now, tz)?;
    let mut blocks: Vec<Draft> = plan
        .blocks
        .iter()
        .map(|b| Draft {
            id: Some(b.id.clone()),
            key: Some(b.key.clone()),
            kind: b.kind,
            title: b.title.clone(),
            start_min: b.start_min,
            end_min: b.end_min,
            recurring_id: b.recurring_id.clone(),
            event_id: b.event_id.clone(),
        })
        .collect();
    blocks.push(Draft {
        id: None,
        key: None,
        recurring_id: None,
        event_id: None,
        ..block
    });
    save(db, date, blocks, now, tz)
}

/// Remove one block from a day's latest plan.
pub fn remove_block<Tz: TimeZone>(
    db: &mut Db,
    date: &str,
    block_id: &str,
    now: i64,
    tz: &Tz,
) -> Result<()> {
    let plan = load(db, Some(date), None, now, tz)?;
    let blocks: Vec<Draft> = plan
        .blocks
        .iter()
        .filter(|b| b.id != block_id)
        .map(|b| Draft {
            id: Some(b.id.clone()),
            key: Some(b.key.clone()),
            kind: b.kind,
            title: b.title.clone(),
            start_min: b.start_min,
            end_min: b.end_min,
            recurring_id: b.recurring_id.clone(),
            event_id: b.event_id.clone(),
        })
        .collect();
    save(db, date, blocks, now, tz)
}

/// Start a new revision of today's plan from the current minute.
pub fn replan<Tz: TimeZone>(db: &mut Db, now: i64, tz: &Tz) -> Result<i64> {
    db.transaction(|conn| {
        let c = clock(conn, now, tz)?;
        let date = c.today.to_string();
        let revs = revisions(conn, &date)?;
        let Some(prev) = revs.last() else {
            return Err(Error::conflict("There is no plan for today yet."));
        };
        let at = c.now_min.clamp(c.window.start, c.window.end);
        let drafts: Vec<Draft> = blocks_of(conn, &prev.meta.id)?
            .iter()
            .map(Block::draft)
            .collect();
        let (kept, redraw) = plan::replan(&drafts, at);
        let rev = new_revision(conn, &date, prev.number + 1, Some(at), now)?;
        for d in kept.iter().chain(&redraw) {
            insert_block(conn, &rev.meta.id, d, now)?;
        }
        Ok(rev.number)
    })
}

/// Start a deep session from a block of today's latest plan: its title is the intention,
/// its remaining length the planned duration.
pub fn start_block<Tz: TimeZone>(
    db: &mut Db,
    block_id: &str,
    now: i64,
    tz: &Tz,
) -> Result<OpenSession> {
    let (new, ok) = {
        let conn = db.conn();
        let block: Block = repo::get(conn, block_id)?;
        let c = clock(conn, now, tz)?;
        let rev: Revision = repo::get(conn, &block.revision_id)?;
        let latest = revisions(conn, &rev.local_date)?.last().map(|r| r.number);
        let ok = rev.local_date == c.today.to_string() && latest == Some(rev.number);
        let remaining = block.end_min - c.now_min.max(block.start_min);
        let new = NewSession {
            intention: if block.title.is_empty() {
                "Deep work".into()
            } else {
                block.title.clone()
            },
            location: String::new(),
            rules: String::new(),
            planned_minutes: remaining.clamp(1, 720),
            plan_block_key: Some(block.key),
        };
        (new, ok && block.kind == BlockKind::Deep && remaining > 0)
    };
    if !ok {
        return Err(Error::conflict(
            "Only a deep block in today's plan that hasn't ended can start a session.",
        ));
    }
    sessions::start(db, new, now, tz)
}

#[cfg(test)]
mod tests;
