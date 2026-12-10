//! Weekly rules that fill days with a block: lectures, TA hours, a daily deep block.
//!
//! A rule copies its block into a day the first time that day is planned (`fill`). The copy
//! is then an ordinary block that remembers its rule: move it, rename it or delete it for
//! that day alone. Changing or stopping a rule updates the copies still ahead of you that
//! you haven't changed yourself; the past, and anything edited by hand, stays as it is.

use chrono::{Datelike, Days, NaiveDate, TimeZone};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::plan::{self, BlockKind, Draft, Window};
use super::{blocks_of, clock, insert_block, new_revision, parse_date, revisions, Block, Clock};
use crate::db::Db;
use crate::repo::{self, entity, Meta};
use crate::{Error, Result};

entity! {
    pub struct RecurringRow in "recurring_blocks" {
        pub kind: BlockKind,
        pub title: String,
        /// JSON array of ISO weekdays.
        pub weekdays: String,
        pub start_min: i64,
        pub end_min: i64,
        pub starts_on: String,
        pub ends_on: Option<String>,
    }
}

/// A weekly rule as the app shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Recurring {
    pub id: String,
    pub kind: BlockKind,
    pub title: String,
    /// ISO weekdays, 1 = Monday, sorted.
    pub weekdays: Vec<u8>,
    pub start_min: i64,
    pub end_min: i64,
    /// Local dates, both inclusive. No end date repeats until stopped.
    pub starts_on: String,
    pub ends_on: Option<String>,
}

/// How a block repeats, as set in the plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Repeat {
    pub weekdays: Vec<u8>,
    pub ends_on: Option<String>,
}

/// The rule after a change, and the days its block could not be placed on.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RecurringChange {
    pub rule: Option<Recurring>,
    /// Local dates where the block would have overlapped something, so it wasn't added.
    pub skipped: Vec<String>,
}

impl Recurring {
    /// Whether the rule puts its block on `day`.
    pub fn applies(&self, day: NaiveDate) -> bool {
        let weekday = day.weekday().number_from_monday() as u8;
        let starts = self.starts_on.parse::<NaiveDate>().ok();
        let ends = self
            .ends_on
            .as_deref()
            .and_then(|e| e.parse::<NaiveDate>().ok());
        self.weekdays.contains(&weekday)
            && starts.is_some_and(|s| day >= s)
            && ends.is_none_or(|e| day <= e)
    }

    /// A copy nobody has changed still looks exactly like its rule.
    fn is_copy(&self, b: &Draft) -> bool {
        b.kind == self.kind
            && b.title == self.title
            && b.start_min == self.start_min
            && b.end_min == self.end_min
    }

    fn draft(&self) -> Draft {
        Draft {
            id: None,
            key: None,
            kind: self.kind,
            title: self.title.clone(),
            start_min: self.start_min,
            end_min: self.end_min,
            recurring_id: Some(self.id.clone()),
            event_id: None,
        }
    }

    fn validate(&self) -> Result<()> {
        if self.weekdays.is_empty() {
            return Err(Error::invalid("Pick at least one day of the week."));
        }
        if self.weekdays.iter().any(|d| !(1..=7).contains(d)) {
            return Err(Error::invalid("Days of the week run from 1 to 7."));
        }
        if self.start_min >= self.end_min {
            return Err(Error::invalid(
                "A repeating block must end after it starts.",
            ));
        }
        let starts = parse_date(&self.starts_on)?;
        if let Some(e) = &self.ends_on {
            if parse_date(e)? < starts {
                return Err(Error::invalid("The last day comes before the first."));
            }
        }
        Ok(())
    }

    fn from_row(row: RecurringRow) -> Result<Self> {
        Ok(Self {
            weekdays: serde_json::from_str(&row.weekdays)?,
            id: row.meta.id,
            kind: row.kind,
            title: row.title,
            start_min: row.start_min,
            end_min: row.end_min,
            starts_on: row.starts_on,
            ends_on: row.ends_on,
        })
    }

    fn write_to(&self, row: &mut RecurringRow) -> Result<()> {
        row.kind = self.kind;
        row.title = self.title.clone();
        row.weekdays = serde_json::to_string(&self.weekdays)?;
        row.start_min = self.start_min;
        row.end_min = self.end_min;
        row.starts_on = self.starts_on.clone();
        row.ends_on = self.ends_on.clone();
        Ok(())
    }
}

fn normalised(mut weekdays: Vec<u8>) -> Vec<u8> {
    weekdays.sort_unstable();
    weekdays.dedup();
    weekdays
}

/// Whether `candidate` can join `blocks` without overlapping, inside the day, and not
/// before `earliest`.
fn fits(blocks: &[Draft], candidate: &Draft, window: Window, earliest: i64) -> bool {
    if candidate.start_min < earliest {
        return false;
    }
    let mut all = blocks.to_vec();
    all.push(candidate.clone());
    plan::validate(&all, window).is_ok()
}

fn rules(conn: &Connection, order: &'static str) -> Result<Vec<Recurring>> {
    repo::find::<RecurringRow>(conn, order, &[])?
        .into_iter()
        .map(Recurring::from_row)
        .collect()
}

/// Every rule that has not been deleted, ended ones included, earliest in the day first.
pub fn list(db: &Db) -> Result<Vec<Recurring>> {
    rules(db.conn(), "1 ORDER BY start_min, created_at")
}

/// Plan an unplanned day (today or later) from the imported timetable and the rules, in one
/// step. Commitments may overlap anything; when two other rules collide, the older one wins.
/// Does nothing when no event or rule applies.
pub(super) fn fill(conn: &Connection, day: NaiveDate, c: &Clock, now: i64) -> Result<()> {
    let mut drafts: Vec<Draft> = super::events::drafts_on(conn, day, c.window)?;
    let mut applying: Vec<Recurring> = rules(conn, "1 ORDER BY created_at, id")?
        .into_iter()
        .filter(|r| r.applies(day))
        .collect();
    applying.sort_by_key(|r| r.kind != BlockKind::Commitment);
    for rule in &applying {
        let d = rule.draft();
        if fits(&drafts, &d, c.window, i64::MIN) {
            drafts.push(d);
        }
    }
    if drafts.is_empty() {
        return Ok(());
    }
    // `load` only borrows the database, and may run inside a caller's transaction.
    conn.execute_batch("SAVEPOINT fill_day")?;
    let result = (|| {
        let rev = new_revision(conn, &day.to_string(), 1, None, now)?;
        for d in &drafts {
            insert_block(conn, &rev.meta.id, d, now)?;
        }
        Ok(())
    })();
    match result {
        Ok(()) => conn.execute_batch("RELEASE fill_day")?,
        Err(_) => conn.execute_batch("ROLLBACK TO fill_day; RELEASE fill_day")?,
    }
    result
}

/// The earliest minute a rule may still change on `day`: nothing before now today, nothing
/// before a re-plan point. `None` for past days.
pub(super) fn earliest(day: NaiveDate, c: &Clock, replan_from: Option<i64>) -> Option<i64> {
    if day < c.today {
        return None;
    }
    let now = if day == c.today { c.now_min } else { i64::MIN };
    Some(now.max(replan_from.unwrap_or(i64::MIN)))
}

/// Planned days from `from` on, in order.
fn planned_days(conn: &Connection, from: NaiveDate) -> Result<Vec<NaiveDate>> {
    let mut stmt = conn.prepare(
        "SELECT DISTINCT local_date FROM plan_revisions
         WHERE deleted_at IS NULL AND local_date >= ?1 ORDER BY local_date",
    )?;
    let days = stmt
        .query_map([from.to_string()], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    days.iter().map(|d| parse_date(d)).collect()
}

/// Bring already-planned days from `from` on in line with a rule that went from `old` to
/// `new` (`None`: didn't exist, or no longer does). Only copies nobody changed, and only
/// where they haven't started, are touched. A day the rule newly applies to gets the block
/// if it fits; days it already applied to and where the copy was deleted stay without.
/// Returns the days where the block didn't fit.
fn sync(
    conn: &Connection,
    old: Option<&Recurring>,
    new: Option<&Recurring>,
    from: NaiveDate,
    c: &Clock,
    now: i64,
) -> Result<Vec<String>> {
    let Some(id) = new.or(old).map(|r| r.id.clone()) else {
        return Ok(Vec::new());
    };
    let mut skipped = Vec::new();
    for day in planned_days(conn, from.max(c.today))? {
        let date = day.to_string();
        let Some(rev) = revisions(conn, &date)?.pop() else {
            continue;
        };
        let Some(earliest) = earliest(day, c, rev.replan_from) else {
            continue;
        };
        let blocks = blocks_of(conn, &rev.meta.id)?;
        let applies_now = new.is_some_and(|r| r.applies(day));
        let applied_before = old.is_some_and(|r| r.applies(day));
        let copies: Vec<&Block> = blocks
            .iter()
            .filter(|b| b.recurring_id.as_deref() == Some(id.as_str()))
            .collect();

        if copies.is_empty() {
            if let (Some(rule), true, false) = (new, applies_now, applied_before) {
                let others: Vec<Draft> = blocks.iter().map(Block::draft).collect();
                let d = rule.draft();
                if fits(&others, &d, c.window, earliest) {
                    insert_block(conn, &rev.meta.id, &d, now)?;
                } else {
                    skipped.push(date.clone());
                }
            }
            continue;
        }
        for copy in copies {
            let untouched = old.is_some_and(|r| r.is_copy(&copy.draft()));
            if !untouched || copy.start_min < earliest {
                continue;
            }
            match new.filter(|_| applies_now) {
                None => repo::soft_delete::<Block>(conn, &copy.meta.id, now)?,
                Some(rule) => {
                    let others: Vec<Draft> = blocks
                        .iter()
                        .filter(|b| b.meta.id != copy.meta.id)
                        .map(Block::draft)
                        .collect();
                    if !fits(&others, &rule.draft(), c.window, earliest) {
                        skipped.push(date.clone());
                        continue;
                    }
                    let mut b = copy.clone();
                    b.kind = rule.kind;
                    b.title = rule.title.clone();
                    b.start_min = rule.start_min;
                    b.end_min = rule.end_min;
                    if b != *copy {
                        repo::update(conn, &mut b, now)?;
                    }
                }
            }
        }
    }
    Ok(skipped)
}

/// A block of the latest plan of `date`, with the day's clock, for a rule change.
fn source_block(conn: &Connection, date: &str, block_id: &str) -> Result<Block> {
    let block: Block = repo::get(conn, block_id)?;
    let latest = revisions(conn, date)?.pop();
    if latest.is_none_or(|r| r.meta.id != block.revision_id) {
        return Err(Error::conflict("The plan changed elsewhere. Reload it."));
    }
    Ok(block)
}

/// Make a block of `date`'s plan repeat weekly from that day. Days already planned get it
/// too where it fits; other days get it when you first open them.
pub fn create<Tz: TimeZone>(
    db: &mut Db,
    date: &str,
    block_id: &str,
    repeat: Repeat,
    now: i64,
    tz: &Tz,
) -> Result<RecurringChange> {
    let day = parse_date(date)?;
    db.transaction(|conn| {
        let c = clock(conn, now, tz)?;
        if day < c.today {
            return Err(Error::conflict("Past days cannot be changed."));
        }
        let mut block = source_block(conn, date, block_id)?;
        if block.recurring_id.is_some() {
            return Err(Error::conflict("This block already repeats."));
        }
        if block.event_id.is_some() {
            return Err(Error::conflict(
                "This block comes from your imported timetable, which already repeats it.",
            ));
        }
        let mut row = RecurringRow {
            meta: Meta::new(now),
            kind: block.kind,
            title: block.title.clone(),
            weekdays: String::new(),
            start_min: block.start_min,
            end_min: block.end_min,
            starts_on: date.to_owned(),
            ends_on: None,
        };
        let rule = Recurring {
            id: row.meta.id.clone(),
            kind: block.kind,
            title: block.title.clone(),
            weekdays: normalised(repeat.weekdays),
            start_min: block.start_min,
            end_min: block.end_min,
            starts_on: date.to_owned(),
            ends_on: repeat.ends_on,
        };
        rule.validate()?;
        rule.write_to(&mut row)?;
        repo::insert(conn, &row)?;
        if rule.applies(day) {
            block.recurring_id = Some(rule.id.clone());
            repo::update(conn, &mut block, now)?;
        }
        let skipped = sync(conn, None, Some(&rule), day, &c, now)?;
        Ok(RecurringChange {
            rule: Some(rule),
            skipped,
        })
    })
}

/// Give a rule this block's title, kind and times and a new repeat, from the block's day on
/// ("this and following"). Upcoming copies from that day that you haven't changed follow.
///
/// Edited on the rule's first day, or today: the rule changes in place. Edited on a later
/// day: the rule splits, so earlier days keep what they had. The old rule ends the day
/// before, and a new one starts on the block's day with its copies moved over.
pub fn update<Tz: TimeZone>(
    db: &mut Db,
    rule_id: &str,
    date: &str,
    block_id: &str,
    repeat: Repeat,
    now: i64,
    tz: &Tz,
) -> Result<RecurringChange> {
    let day = parse_date(date)?;
    db.transaction(|conn| {
        let c = clock(conn, now, tz)?;
        if day < c.today {
            return Err(Error::conflict("Past days cannot be changed."));
        }
        let old = Recurring::from_row(repo::get(conn, rule_id)?)?;
        let block = source_block(conn, date, block_id)?;
        if block.recurring_id.as_deref() != Some(rule_id) {
            return Err(Error::conflict("This block doesn't come from that rule."));
        }
        let changed = Recurring {
            kind: block.kind,
            title: block.title.clone(),
            start_min: block.start_min,
            end_min: block.end_min,
            weekdays: normalised(repeat.weekdays),
            ends_on: repeat.ends_on,
            ..old.clone()
        };
        let starts = parse_date(&old.starts_on)?;
        if day <= starts.max(c.today) {
            changed.validate()?;
            let mut row: RecurringRow = repo::get(conn, rule_id)?;
            changed.write_to(&mut row)?;
            repo::update(conn, &mut row, now)?;
            let skipped = sync(conn, Some(&old), Some(&changed), c.today, &c, now)?;
            return Ok(RecurringChange {
                rule: Some(changed),
                skipped,
            });
        }

        // Split: a new rule from `day`, the old one ending the day before.
        let mut new_row = RecurringRow {
            meta: Meta::new(now),
            kind: changed.kind,
            title: String::new(),
            weekdays: String::new(),
            start_min: 0,
            end_min: 0,
            starts_on: String::new(),
            ends_on: None,
        };
        let new = Recurring {
            id: new_row.meta.id.clone(),
            starts_on: date.to_owned(),
            ..changed
        };
        new.validate()?;
        new.write_to(&mut new_row)?;
        repo::insert(conn, &new_row)?;

        let last = (day - Days::new(1)).to_string();
        let ended = Recurring {
            ends_on: Some(match &old.ends_on {
                Some(e) if *e < last => e.clone(),
                _ => last,
            }),
            ..old.clone()
        };
        let mut old_row: RecurringRow = repo::get(conn, rule_id)?;
        ended.write_to(&mut old_row)?;
        repo::update(conn, &mut old_row, now)?;

        // Copies from `day` on belong to the new rule, changed by hand or not.
        for d in planned_days(conn, day)? {
            let Some(rev) = revisions(conn, &d.to_string())?.pop() else {
                continue;
            };
            for mut b in blocks_of(conn, &rev.meta.id)? {
                if b.recurring_id.as_deref() == Some(rule_id) {
                    b.recurring_id = Some(new.id.clone());
                    repo::update(conn, &mut b, now)?;
                }
            }
        }
        // Then bring them in line as if the old rule had always been the new one's.
        let before = Recurring {
            id: new.id.clone(),
            ..old
        };
        let skipped = sync(conn, Some(&before), Some(&new), day, &c, now)?;
        Ok(RecurringChange {
            rule: Some(new),
            skipped,
        })
    })
}

/// Stop a rule from `from` on: its last day becomes the day before (a rule stopped on or
/// before its first day is deleted). Upcoming copies nobody changed go, and so does the
/// copy on `from` itself, changed or not, unless it is locked by a re-plan.
pub fn stop<Tz: TimeZone>(
    db: &mut Db,
    rule_id: &str,
    from: &str,
    now: i64,
    tz: &Tz,
) -> Result<RecurringChange> {
    let from_day = parse_date(from)?;
    db.transaction(|conn| {
        let c = clock(conn, now, tz)?;
        let old = Recurring::from_row(repo::get(conn, rule_id)?)?;
        let from_day = from_day.max(c.today);
        let starts = parse_date(&old.starts_on)?;
        let new = if from_day <= starts {
            repo::soft_delete::<RecurringRow>(conn, rule_id, now)?;
            None
        } else {
            let last = from_day - Days::new(1);
            let ends_on = match old.ends_on.as_deref().map(parse_date).transpose()? {
                Some(e) if e < last => e,
                _ => last,
            };
            let new = Recurring {
                ends_on: Some(ends_on.to_string()),
                ..old.clone()
            };
            let mut row: RecurringRow = repo::get(conn, rule_id)?;
            new.write_to(&mut row)?;
            repo::update(conn, &mut row, now)?;
            Some(new)
        };
        // The copy on the day you stopped it goes even if you had changed it, unless it
        // is already behind you.
        let date = from_day.to_string();
        if let Some(rev) = revisions(conn, &date)?.pop() {
            for b in blocks_of(conn, &rev.meta.id)? {
                let over = from_day == c.today && b.end_min <= c.now_min;
                let locked = plan::is_locked(&b.draft(), rev.replan_from);
                if b.recurring_id.as_deref() == Some(rule_id) && !locked && !over {
                    repo::soft_delete::<Block>(conn, &b.meta.id, now)?;
                }
            }
        }
        let skipped = sync(conn, Some(&old), new.as_ref(), from_day, &c, now)?;
        Ok(RecurringChange { rule: new, skipped })
    })
}

#[cfg(test)]
mod tests;
