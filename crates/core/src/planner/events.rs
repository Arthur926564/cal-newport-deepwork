//! Imported timetable events in day plans (D29). Like a weekly rule's block, an event is
//! copied into a day the first time the day is planned (`drafts_on`, called by `fill`); the
//! copy is then an ordinary commitment that remembers its event. When the file is updated,
//! `sync` brings already-planned days in line: only copies nobody changed, and only where
//! they haven't started (nor sit before a re-plan point), are touched; the past never is.
//! An update edits the latest revision in place: it is never a re-plan.

use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
use rusqlite::Connection;

use super::plan::{BlockKind, Draft, Window};
use super::recurring::earliest;
use super::{blocks_of, insert_block, revisions, Block, Clock};
use crate::repo;
use crate::Result;

/// Stored wall times: "YYYY-MM-DDTHH:MM", fixed width, so text order is time order.
pub(crate) const FORMAT: &str = "%Y-%m-%dT%H:%M";

pub(crate) fn format(t: NaiveDateTime) -> String {
    t.format(FORMAT).to_string()
}

pub(crate) fn parse(t: &str) -> Option<NaiveDateTime> {
    NaiveDateTime::parse_from_str(t, FORMAT).ok()
}

/// Where the plan day `day` begins, as a wall time.
pub(crate) fn day_begins(day: NaiveDate, window: Window) -> NaiveDateTime {
    day.and_time(NaiveTime::MIN) + chrono::Duration::minutes(window.start)
}

/// The plan day a wall time belongs to: before the day-start hour, it is the previous one.
pub(crate) fn plan_day(t: NaiveDateTime, window: Window) -> NaiveDate {
    (t - chrono::Duration::minutes(window.start)).date()
}

/// An event's plan day and its minutes from that day's midnight (00:30 after a 04:00 start
/// is 1470). `None` when it runs past the end of the plan day.
pub(crate) fn place(
    start: NaiveDateTime,
    end: NaiveDateTime,
    window: Window,
) -> Option<(NaiveDate, i64, i64)> {
    let day = plan_day(start, window);
    let midnight = day.and_time(NaiveTime::MIN);
    let start_min = (start - midnight).num_minutes();
    let end_min = (end - midnight).num_minutes();
    (start_min < end_min && end_min <= window.end).then_some((day, start_min, end_min))
}

/// An event as the planner sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Event {
    pub id: String,
    pub start: NaiveDateTime,
    pub end: NaiveDateTime,
    pub title: String,
}

impl Event {
    fn placed(&self, window: Window) -> Option<(NaiveDate, Draft)> {
        let (day, start_min, end_min) = place(self.start, self.end, window)?;
        Some((
            day,
            Draft {
                id: None,
                key: None,
                kind: BlockKind::Commitment,
                title: self.title.clone(),
                start_min,
                end_min,
                recurring_id: None,
                event_id: Some(self.id.clone()),
            },
        ))
    }
}

/// The blocks the imported events put on `day`, for planning it the first time.
pub(super) fn drafts_on(conn: &Connection, day: NaiveDate, window: Window) -> Result<Vec<Draft>> {
    let from = format(day_begins(day, window));
    let to = format(day_begins(day + chrono::Days::new(1), window));
    let mut stmt = conn.prepare(
        "SELECT id, local_start, local_end, title FROM calendar_events
         WHERE deleted_at IS NULL AND local_start >= ?1 AND local_start < ?2
         ORDER BY local_start, title, id",
    )?;
    let rows = stmt
        .query_map([from, to], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows
        .into_iter()
        .filter_map(|(id, start, end, title)| {
            let event = Event {
                id,
                start: parse(&start)?,
                end: parse(&end)?,
                title,
            };
            event.placed(window).map(|(_, d)| d)
        })
        .collect())
}

/// A copy nobody has changed still looks exactly like its event.
fn is_copy(block: &Block, event: &Draft) -> bool {
    block.kind == BlockKind::Commitment
        && block.title == event.title
        && block.start_min == event.start_min
        && block.end_min == event.end_min
}

/// Bring already-planned days, today on, in line with events that went from `old` to `new`
/// (`None`: added, or removed). A copy you deleted stays deleted unless its event moved to
/// another day. Commitments may overlap anything, so a new copy always fits.
pub(crate) fn sync(
    conn: &Connection,
    changes: &[(Option<Event>, Option<Event>)],
    c: &Clock,
    now: i64,
) -> Result<()> {
    for (old, new) in changes {
        let old = old.as_ref().and_then(|e| e.placed(c.window));
        let new = new.as_ref().and_then(|e| e.placed(c.window));
        let same_day = matches!((&old, &new), (Some((a, _)), Some((b, _))) if a == b);
        if let Some((day, before)) = &old {
            let after = new.as_ref().filter(|_| same_day).map(|(_, d)| d);
            change_copies(conn, *day, before, after, c, now)?;
        }
        if let Some((day, draft)) = &new {
            if !same_day {
                add_copy(conn, *day, draft, c, now)?;
            }
        }
    }
    Ok(())
}

/// On `day`, replace (or with `after` = `None`, remove) the untouched copies of `before`.
fn change_copies(
    conn: &Connection,
    day: NaiveDate,
    before: &Draft,
    after: Option<&Draft>,
    c: &Clock,
    now: i64,
) -> Result<()> {
    let Some(rev) = revisions(conn, &day.to_string())?.pop() else {
        return Ok(());
    };
    let Some(earliest) = earliest(day, c, rev.replan_from) else {
        return Ok(());
    };
    // A re-plan may have cut a copy in two: every piece carries the event.
    for copy in blocks_of(conn, &rev.meta.id)?
        .iter()
        .filter(|b| b.event_id == before.event_id)
    {
        if !is_copy(copy, before) || copy.start_min < earliest {
            continue;
        }
        match after {
            None => repo::soft_delete::<Block>(conn, &copy.meta.id, now)?,
            Some(a) if a.start_min >= earliest => {
                let mut b = copy.clone();
                b.title = a.title.clone();
                b.start_min = a.start_min;
                b.end_min = a.end_min;
                if b != *copy {
                    repo::update(conn, &mut b, now)?;
                }
            }
            // Moved to before now (or the re-plan point): leave the copy as it was.
            Some(_) => {}
        }
    }
    Ok(())
}

/// After a calendar is removed: the copies you kept become ordinary blocks (no longer "from
/// your timetable", and free to repeat weekly).
pub(crate) fn unlink(conn: &Connection, event_id: &str, now: i64) -> Result<()> {
    for mut b in repo::find::<Block>(conn, "event_id = ?1", &[&event_id])? {
        b.event_id = None;
        repo::update(conn, &mut b, now)?;
    }
    Ok(())
}

/// Add an event's copy to `day`, if the day is planned and the time is still ahead.
fn add_copy(conn: &Connection, day: NaiveDate, draft: &Draft, c: &Clock, now: i64) -> Result<()> {
    let Some(rev) = revisions(conn, &day.to_string())?.pop() else {
        // Not planned yet: the event is added when the day is first opened.
        return Ok(());
    };
    let Some(earliest) = earliest(day, c, rev.replan_from) else {
        return Ok(());
    };
    if draft.start_min >= earliest {
        insert_block(conn, &rev.meta.id, draft, now)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const W4: Window = Window {
        start: 240,
        end: 1680,
    };

    fn t(s: &str) -> NaiveDateTime {
        parse(s).unwrap()
    }

    #[test]
    fn events_land_on_their_plan_day() {
        let day: NaiveDate = "2026-09-14".parse().unwrap();
        assert_eq!(
            place(t("2026-09-14T09:15"), t("2026-09-14T11:00"), W4),
            Some((day, 555, 660))
        );
        // 00:30 is still the evening before when the day starts at 04:00.
        assert_eq!(
            place(t("2026-09-15T00:30"), t("2026-09-15T01:30"), W4),
            Some((day, 1470, 1530))
        );
        // Midnight as the day start.
        let w0 = Window::for_day_start(0);
        assert_eq!(
            place(t("2026-09-15T00:30"), t("2026-09-15T01:30"), w0),
            Some((day.succ_opt().unwrap(), 30, 90))
        );
        // Running past the end of the plan day (04:00 next morning): left out.
        assert_eq!(
            place(t("2026-09-15T03:00"), t("2026-09-15T05:00"), W4),
            None
        );
        assert_eq!(format(t("2026-09-15T03:00")), "2026-09-15T03:00");
    }
}
