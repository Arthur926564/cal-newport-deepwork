//! 4DX scoreboard: one wildly important goal, a weekly deep-hours target (the lead measure),
//! and logged deep minutes per day. Planned or unlogged time never counts.

pub mod score;

use std::collections::BTreeMap;

use chrono::{Days, NaiveDate, TimeZone};
use rusqlite::Connection;
use serde::Serialize;
use ts_rs::TS;

use crate::db::Db;
use crate::repo::{self, entity, Meta};
use crate::time::{self, week_start, weekday_from_number};
use crate::{settings, Error, Result};
use score::DailyMinutes;

entity! {
    #[ts(export)]
    pub struct Goal in "goals" {
        pub statement: String,
        pub started_on: String,
        pub ended_on: Option<String>,
    }
}

entity! {
    #[ts(export)]
    pub struct WeekTarget in "week_targets" {
        pub week_start: String,
        pub target_minutes: i64,
    }
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Day {
    pub date: String,
    pub minutes: i64,
    pub level: u8,
    pub is_future: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Week {
    pub start: String,
    pub target_minutes: i64,
    pub total_minutes: i64,
    pub days: Vec<Day>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Scoreboard {
    pub today: String,
    pub today_minutes: i64,
    pub goal: Option<Goal>,
    /// Whether a target was ever set (otherwise the default applies).
    pub target_is_default: bool,
    pub this_week: Week,
    pub last_week: Week,
    pub streak_weeks: u32,
    /// Oldest first; the last entry is the current week.
    pub heatmap: Vec<Week>,
}

pub(crate) struct Context {
    pub today: NaiveDate,
    pub first_day: chrono::Weekday,
}

pub(crate) fn context<Tz: TimeZone>(conn: &Connection, now: i64, tz: &Tz) -> Result<Context> {
    let s = settings::load(conn)?;
    Ok(Context {
        today: time::local_date(now, tz, s.day_start_hour),
        first_day: weekday_from_number(s.week_starts_on).unwrap_or(chrono::Weekday::Mon),
    })
}

/// Logged deep minutes per local day, all time.
pub fn daily_minutes(conn: &Connection) -> Result<DailyMinutes> {
    let mut stmt = conn.prepare(
        "SELECT local_date, sum(logged_minutes) FROM sessions
         WHERE deleted_at IS NULL AND logged_minutes IS NOT NULL
         GROUP BY local_date",
    )?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?;
    let mut out = DailyMinutes::new();
    for row in rows {
        let (date, minutes) = row?;
        if let Ok(date) = date.parse() {
            out.insert(date, minutes);
        }
    }
    Ok(out)
}

pub fn targets(conn: &Connection) -> Result<BTreeMap<NaiveDate, i64>> {
    Ok(repo::find::<WeekTarget>(conn, "", &[])?
        .into_iter()
        .filter_map(|t| Some((t.week_start.parse().ok()?, t.target_minutes)))
        .collect())
}

pub fn active_goal(conn: &Connection) -> Result<Option<Goal>> {
    repo::find_one(conn, "ended_on IS NULL", &[])
}

fn week(
    start: NaiveDate,
    today: NaiveDate,
    daily: &DailyMinutes,
    targets: &BTreeMap<NaiveDate, i64>,
) -> Week {
    let target = score::target_for(start, targets);
    Week {
        start: start.to_string(),
        target_minutes: target,
        total_minutes: score::week_total(daily, start),
        days: score::days_of_week(start)
            .iter()
            .map(|d| {
                let minutes = daily.get(d).copied().unwrap_or(0);
                Day {
                    date: d.to_string(),
                    minutes,
                    level: score::level(minutes, target),
                    is_future: *d > today,
                }
            })
            .collect(),
    }
}

pub fn load<Tz: TimeZone>(db: &Db, now: i64, tz: &Tz) -> Result<Scoreboard> {
    let conn = db.conn();
    let Context { today, first_day } = context(conn, now, tz)?;
    let daily = daily_minutes(conn)?;
    let targets = targets(conn)?;
    let current = week_start(today, first_day);
    let first = score::heatmap_start(today, first_day);
    Ok(Scoreboard {
        today: today.to_string(),
        today_minutes: daily.get(&today).copied().unwrap_or(0),
        goal: active_goal(conn)?,
        target_is_default: targets.is_empty(),
        this_week: week(current, today, &daily, &targets),
        last_week: week(current - Days::new(7), today, &daily, &targets),
        streak_weeks: score::week_streak(&daily, &targets, today, first_day),
        heatmap: (0..score::HEATMAP_WEEKS)
            .map(|i| week(first + Days::new(7 * i), today, &daily, &targets))
            .collect(),
    })
}

/// Replace the active goal. The old one is kept with an end date.
pub fn set_goal<Tz: TimeZone>(db: &mut Db, statement: &str, now: i64, tz: &Tz) -> Result<Goal> {
    let statement = statement.trim();
    if statement.is_empty() {
        return Err(Error::invalid("Write the goal in one sentence."));
    }
    db.transaction(|conn| {
        let today = context(conn, now, tz)?.today.to_string();
        if let Some(mut old) = active_goal(conn)? {
            if old.statement == statement {
                return Ok(old);
            }
            old.ended_on = Some(today.clone());
            repo::update(conn, &mut old, now)?;
        }
        let goal = Goal {
            meta: Meta::new(now),
            statement: statement.to_owned(),
            started_on: today,
            ended_on: None,
        };
        repo::insert(conn, &goal)?;
        Ok(goal)
    })
}

pub fn goal_history(db: &Db) -> Result<Vec<Goal>> {
    repo::find(
        db.conn(),
        "1 ORDER BY started_on DESC, created_at DESC",
        &[],
    )
}

/// Set the target for the week containing `week_of` (defaults to the current week) and,
/// by carry-forward, later weeks. Earlier weeks keep their targets.
pub fn set_target<Tz: TimeZone>(
    db: &mut Db,
    minutes: i64,
    week_of: Option<NaiveDate>,
    now: i64,
    tz: &Tz,
) -> Result<WeekTarget> {
    if !(30..=100 * 60).contains(&minutes) {
        return Err(Error::invalid(
            "Set a weekly target between 0.5 and 100 hours.",
        ));
    }
    db.transaction(|conn| {
        let ctx = context(conn, now, tz)?;
        let start = week_start(week_of.unwrap_or(ctx.today), ctx.first_day);
        // Pin the past: if earlier weeks were relying on the default, record it explicitly
        // so a first-ever target set today cannot reach back.
        if targets(conn)?.is_empty() {
            if let Some(first) = daily_minutes(conn)?.keys().next() {
                let first = week_start(*first, ctx.first_day);
                if first < start {
                    repo::insert(
                        conn,
                        &WeekTarget {
                            meta: Meta::new(now),
                            week_start: first.to_string(),
                            target_minutes: score::DEFAULT_TARGET_MINUTES,
                        },
                    )?;
                }
            }
        }
        let key = start.to_string();
        let row = match repo::find_one::<WeekTarget>(conn, "week_start = ?1", &[&key])? {
            Some(mut row) => {
                row.target_minutes = minutes;
                repo::update(conn, &mut row, now)?;
                row
            }
            None => {
                let row = WeekTarget {
                    meta: Meta::new(now),
                    week_start: key,
                    target_minutes: minutes,
                };
                repo::insert(conn, &row)?;
                row
            }
        };
        Ok(row)
    })
}

#[cfg(test)]
mod tests {
    use chrono::Utc;

    use super::*;
    use crate::sessions::{self, NewSession, SessionLog};

    const DAY: i64 = 86_400_000;
    /// 2026-12-05 12:00 UTC, a Saturday.
    fn noon(offset_days: i64) -> i64 {
        1_796_472_000_000 + offset_days * DAY
    }

    fn work(db: &mut Db, at: i64, minutes: i64, log: Option<i64>) {
        sessions::start(
            db,
            NewSession {
                intention: "x".into(),
                planned_minutes: 60,
                ..Default::default()
            },
            at,
            &Utc,
        )
        .unwrap();
        let ended = sessions::end(db, false, at + minutes * 60_000).unwrap();
        if let Some(m) = log {
            sessions::log(
                db,
                &ended.session.meta.id,
                SessionLog {
                    minutes: m,
                    quality: 3,
                    accomplished: String::new(),
                    distraction_notes: String::new(),
                },
                at + minutes * 60_000,
            )
            .unwrap();
        }
    }

    #[test]
    fn only_logged_minutes_count() {
        let mut db = Db::open_in_memory().unwrap();
        assert_eq!(
            chrono::DateTime::from_timestamp_millis(noon(0))
                .unwrap()
                .to_rfc3339(),
            "2026-12-05T12:00:00+00:00"
        );
        work(&mut db, noon(0), 60, Some(45));
        work(&mut db, noon(0) + 2 * 3_600_000, 30, None); // ended, never logged
        work(&mut db, noon(-1), 90, Some(90));
        let s = load(&db, noon(0) + 4 * 3_600_000, &Utc).unwrap();
        assert_eq!(s.today, "2026-12-05");
        assert_eq!(s.today_minutes, 45);
        assert_eq!(s.this_week.start, "2026-11-30");
        assert_eq!(s.this_week.total_minutes, 135);
        assert_eq!(s.this_week.days[5].minutes, 45);
        assert!(s.this_week.days[6].is_future);
        assert_eq!(s.heatmap.len(), 12);
        assert_eq!(s.heatmap[11].start, s.this_week.start);
        assert!(s.target_is_default);
    }

    #[test]
    fn deleted_sessions_do_not_count() {
        let mut db = Db::open_in_memory().unwrap();
        work(&mut db, noon(0), 60, Some(60));
        let id = sessions::recent(&db, 1).unwrap()[0].meta.id.clone();
        sessions::delete(&mut db, &id, noon(0) + DAY / 4).unwrap();
        assert_eq!(load(&db, noon(0), &Utc).unwrap().today_minutes, 0);
    }

    #[test]
    fn changing_the_target_leaves_past_weeks_alone() {
        let mut db = Db::open_in_memory().unwrap();
        work(&mut db, noon(-14), 60, Some(60));
        set_target(&mut db, 900, None, noon(0), &Utc).unwrap();
        let s = load(&db, noon(0), &Utc).unwrap();
        assert_eq!(s.this_week.target_minutes, 900);
        assert_eq!(s.last_week.target_minutes, score::DEFAULT_TARGET_MINUTES);
        set_target(&mut db, 300, None, noon(7), &Utc).unwrap();
        let s = load(&db, noon(7), &Utc).unwrap();
        assert_eq!(
            (s.this_week.target_minutes, s.last_week.target_minutes),
            (300, 900)
        );
        assert!(set_target(&mut db, 0, None, noon(7), &Utc).is_err());
    }

    #[test]
    fn a_new_goal_retires_the_old_one() {
        let mut db = Db::open_in_memory().unwrap();
        set_goal(&mut db, "Submit the thesis", noon(-30), &Utc).unwrap();
        set_goal(&mut db, "Submit the thesis", noon(-29), &Utc).unwrap();
        set_goal(&mut db, "Ship v1 of the compiler", noon(0), &Utc).unwrap();
        let s = load(&db, noon(0), &Utc).unwrap();
        assert_eq!(s.goal.unwrap().statement, "Ship v1 of the compiler");
        let history = goal_history(&db).unwrap();
        assert_eq!(history.len(), 2);
        assert_eq!(history[1].ended_on.as_deref(), Some("2026-12-05"));
        assert!(set_goal(&mut db, " ", noon(0), &Utc).is_err());
    }
}
