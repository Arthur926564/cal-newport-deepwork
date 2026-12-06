//! Guided weekly review: last week's numbers, best and worst sessions, distraction patterns,
//! a reflection, next week's target and next week's deep blocks.

use chrono::{Datelike, Days, NaiveDate, TimeZone, Timelike, Weekday};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::db::Db;
use crate::planner::{self, BlockKind};
use crate::repo::{self, entity, Meta};
use crate::scoreboard::{self, context, score};
use crate::sessions::{Distraction, Session, SessionStatus};
use crate::time::week_start;
use crate::{Error, Result};

entity! {
    #[ts(export)]
    pub struct WeeklyReview in "weekly_reviews" {
        pub week_start: String,
        pub logged_minutes: i64,
        pub target_minutes: i64,
        pub went_well: String,
        pub to_change: String,
        pub next_target_minutes: Option<i64>,
        pub completed_at: Option<i64>,
    }
}

/// The week a review on `today` is about: this week from the review day on, else last week.
pub fn review_week(today: NaiveDate, review_weekday: Weekday, first_day: Weekday) -> NaiveDate {
    let start = week_start(today, first_day);
    let offset = |d: Weekday| (d.num_days_from_monday() + 7 - first_day.num_days_from_monday()) % 7;
    if offset(today.weekday()) >= offset(review_weekday) {
        start
    } else {
        start - Days::new(7)
    }
}

/// Best: highest quality, then most minutes. Worst: the reverse, and never the best one.
pub fn best_and_worst(sessions: &[Session]) -> (Option<&Session>, Option<&Session>) {
    let logged: Vec<&Session> = sessions.iter().filter(|s| s.logged_at.is_some()).collect();
    let rank = |s: &&Session| (s.quality.unwrap_or(0), s.logged_minutes.unwrap_or(0));
    let best = logged.iter().copied().max_by_key(rank);
    let worst = logged
        .iter()
        .copied()
        .filter(|s| best.is_some_and(|b| b.meta.id != s.meta.id))
        .min_by_key(rank);
    (best, worst)
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DistractionPattern {
    pub total: i64,
    /// Index 0 is the first day of the week.
    pub by_day: Vec<i64>,
    /// Local hour of day, 0–23.
    pub by_hour: Vec<i64>,
    pub sessions_with_urges: i64,
    pub per_deep_hour: Option<f64>,
}

pub fn distraction_pattern<Tz: TimeZone>(
    distractions: &[Distraction],
    week: NaiveDate,
    logged_minutes: i64,
    tz: &Tz,
) -> DistractionPattern {
    let mut p = DistractionPattern {
        by_day: vec![0; 7],
        by_hour: vec![0; 24],
        ..Default::default()
    };
    let mut sessions = std::collections::BTreeSet::new();
    for d in distractions {
        let Ok(date) = d.local_date.parse::<NaiveDate>() else {
            continue;
        };
        let day = (date - week).num_days();
        if !(0..7).contains(&day) {
            continue;
        }
        p.total += 1;
        p.by_day[day as usize] += 1;
        if let Some(t) = chrono::DateTime::from_timestamp_millis(d.occurred_at) {
            p.by_hour[t.with_timezone(tz).hour() as usize] += 1;
        }
        if let Some(s) = &d.session_id {
            sessions.insert(s.clone());
        }
    }
    p.sessions_with_urges = sessions.len() as i64;
    p.per_deep_hour = (logged_minutes > 0).then(|| p.total as f64 * 60.0 / logged_minutes as f64);
    p
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DeepBlock {
    pub id: String,
    pub title: String,
    pub start_min: i64,
    pub end_min: i64,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PlannedDay {
    pub date: String,
    pub deep_blocks: Vec<DeepBlock>,
    /// Lectures, TA hours and other fixed time: the deep blocks fit around these.
    pub commitments: Vec<DeepBlock>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReviewData {
    pub week: scoreboard::Week,
    pub sessions: Vec<Session>,
    pub best: Option<Session>,
    pub worst: Option<Session>,
    pub abandoned: i64,
    pub unlogged: i64,
    pub distractions: DistractionPattern,
    /// Distraction notes written in session logs.
    pub distraction_notes: Vec<String>,
    pub next_week_start: String,
    pub next_week_target: i64,
    pub next_week: Vec<PlannedDay>,
    pub review: Option<WeeklyReview>,
    pub history: Vec<WeeklyReview>,
    pub review_weekday: u8,
}

fn week_sessions(db: &Db, start: NaiveDate) -> Result<Vec<Session>> {
    let (from, to) = (start.to_string(), (start + Days::new(6)).to_string());
    repo::find(
        db.conn(),
        "ended_at IS NOT NULL AND local_date BETWEEN ?1 AND ?2 ORDER BY started_at",
        &[&from, &to],
    )
}

fn review_for(db: &Db, start: &str) -> Result<Option<WeeklyReview>> {
    repo::find_one(db.conn(), "week_start = ?1", &[&start])
}

pub fn load<Tz: TimeZone>(db: &mut Db, now: i64, tz: &Tz) -> Result<ReviewData> {
    let conn = db.conn();
    let ctx = context(conn, now, tz)?;
    let s = crate::settings::load(conn)?;
    let review_day = crate::time::weekday_from_number(s.review_weekday).unwrap_or(Weekday::Fri);
    let start = review_week(ctx.today, review_day, ctx.first_day);
    let next = start + Days::new(7);
    let daily = scoreboard::daily_minutes(conn)?;
    let targets = scoreboard::targets(conn)?;
    let target = score::target_for(start, &targets);
    let week = scoreboard::Week {
        start: start.to_string(),
        target_minutes: target,
        total_minutes: score::week_total(&daily, start),
        days: score::days_of_week(start)
            .iter()
            .map(|d| {
                let minutes = daily.get(d).copied().unwrap_or(0);
                scoreboard::Day {
                    date: d.to_string(),
                    minutes,
                    level: score::level(minutes, target),
                    is_future: *d > ctx.today,
                }
            })
            .collect(),
    };
    let sessions = week_sessions(db, start)?;
    let (best, worst) = best_and_worst(&sessions);
    let (best, worst) = (best.cloned(), worst.cloned());
    let (from, to) = (start.to_string(), (start + Days::new(6)).to_string());
    let distractions: Vec<Distraction> =
        repo::find(conn, "local_date BETWEEN ?1 AND ?2", &[&from, &to])?;
    let mut next_week = Vec::new();
    for d in score::days_of_week(next) {
        let plan = planner::load(db, Some(&d.to_string()), None, now, tz)?;
        let of_kind = |kind: BlockKind| {
            plan.blocks
                .iter()
                .filter(|b| b.kind == kind)
                .map(|b| DeepBlock {
                    id: b.id.clone(),
                    title: b.title.clone(),
                    start_min: b.start_min,
                    end_min: b.end_min,
                })
                .collect()
        };
        next_week.push(PlannedDay {
            date: d.to_string(),
            deep_blocks: of_kind(BlockKind::Deep),
            commitments: of_kind(BlockKind::Commitment),
        });
    }
    Ok(ReviewData {
        distractions: distraction_pattern(&distractions, start, week.total_minutes, tz),
        distraction_notes: sessions
            .iter()
            .filter(|s| !s.distraction_notes.is_empty())
            .map(|s| s.distraction_notes.clone())
            .collect(),
        abandoned: sessions
            .iter()
            .filter(|s| s.status == SessionStatus::Abandoned)
            .count() as i64,
        unlogged: sessions.iter().filter(|s| s.logged_at.is_none()).count() as i64,
        next_week_start: next.to_string(),
        next_week_target: score::target_for(next, &targets),
        review: review_for(db, &start.to_string())?,
        history: repo::find(
            db.conn(),
            "completed_at IS NOT NULL ORDER BY week_start DESC",
            &[],
        )?,
        review_weekday: s.review_weekday,
        best,
        worst,
        sessions,
        week,
        next_week,
    })
}

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReviewInput {
    pub week_start: String,
    pub went_well: String,
    pub to_change: String,
    pub next_target_minutes: Option<i64>,
}

/// Save the review as a draft, or complete it (which also sets next week's target).
pub fn save<Tz: TimeZone>(
    db: &mut Db,
    input: ReviewInput,
    complete: bool,
    now: i64,
    tz: &Tz,
) -> Result<WeeklyReview> {
    let start: NaiveDate = input
        .week_start
        .parse()
        .map_err(|_| Error::invalid("Invalid week."))?;
    if let Some(m) = input.next_target_minutes {
        if !(30..=6000).contains(&m) {
            return Err(Error::invalid(
                "Set a weekly target between 0.5 and 100 hours.",
            ));
        }
    }
    let review = db.transaction(|conn| {
        let daily = scoreboard::daily_minutes(conn)?;
        let target = score::target_for(start, &scoreboard::targets(conn)?);
        let existing: Option<WeeklyReview> =
            repo::find_one(conn, "week_start = ?1", &[&input.week_start])?;
        let exists = existing.is_some();
        let mut r = existing.unwrap_or_else(|| WeeklyReview {
            meta: Meta::new(now),
            week_start: start.to_string(),
            logged_minutes: 0,
            target_minutes: target,
            went_well: String::new(),
            to_change: String::new(),
            next_target_minutes: None,
            completed_at: None,
        });
        // Snapshot the numbers as they stood when the review was written.
        r.logged_minutes = score::week_total(&daily, start);
        r.target_minutes = target;
        r.went_well = input.went_well.trim().to_owned();
        r.to_change = input.to_change.trim().to_owned();
        r.next_target_minutes = input.next_target_minutes;
        if complete {
            r.completed_at = Some(now);
        }
        if exists {
            repo::update(conn, &mut r, now)?;
        } else {
            repo::insert(conn, &r)?;
        }
        Ok(r)
    })?;
    if complete {
        if let Some(m) = input.next_target_minutes {
            scoreboard::set_target(db, m, Some(start + Days::new(7)), now, tz)?;
        }
    }
    Ok(review)
}

pub fn done_for_week(db: &Db, start: NaiveDate) -> Result<bool> {
    Ok(review_for(db, &start.to_string())?.is_some_and(|r| r.completed_at.is_some()))
}

#[cfg(test)]
mod tests {
    use chrono::Utc;

    use super::*;
    use crate::sessions::{self, NewSession, SessionLog};

    fn d(s: &str) -> NaiveDate {
        s.parse().unwrap()
    }

    #[test]
    fn which_week_is_reviewed() {
        // 2026-12-04 is a Friday; weeks start on Monday 11-30.
        let fri = Weekday::Fri;
        assert_eq!(
            review_week(d("2026-12-04"), fri, Weekday::Mon),
            d("2026-11-30")
        );
        assert_eq!(
            review_week(d("2026-12-06"), fri, Weekday::Mon),
            d("2026-11-30")
        );
        assert_eq!(
            review_week(d("2026-12-03"), fri, Weekday::Mon),
            d("2026-11-23")
        );
        // Review on Sunday with Sunday-first weeks: the week that starts that day.
        assert_eq!(
            review_week(d("2026-12-06"), Weekday::Sun, Weekday::Sun),
            d("2026-12-06")
        );
        // Review on Monday with Monday weeks: Monday reviews the week just begun… unless
        // that is not what you want; then pick Sunday as the review day.
        assert_eq!(
            review_week(d("2026-12-07"), Weekday::Mon, Weekday::Mon),
            d("2026-12-07")
        );
    }

    const T0: i64 = 1_796_464_800_000; // 2026-12-05 10:00 UTC, Saturday

    fn work(db: &mut Db, at: i64, minutes: i64, quality: i64) -> String {
        sessions::start(
            db,
            NewSession {
                intention: format!("q{quality}m{minutes}"),
                planned_minutes: 60,
                ..Default::default()
            },
            at,
            &Utc,
        )
        .unwrap();
        let id = sessions::end(db, false, at + minutes * 60_000)
            .unwrap()
            .session
            .meta
            .id;
        sessions::log(
            db,
            &id,
            SessionLog {
                minutes,
                quality,
                accomplished: String::new(),
                distraction_notes: if quality < 3 {
                    "phone".into()
                } else {
                    String::new()
                },
            },
            at + minutes * 60_000,
        )
        .unwrap();
        id
    }

    #[test]
    fn best_worst_and_patterns() {
        let mut db = Db::open_in_memory().unwrap();
        db.conn()
            .execute(
                "INSERT INTO settings VALUES ('s', 1, 1, NULL, 'reviewWeekday', '6')",
                [],
            )
            .unwrap();
        let a = work(&mut db, T0 - 4 * 86_400_000, 90, 5);
        work(&mut db, T0 - 3 * 86_400_000, 30, 5);
        let c = work(&mut db, T0 - 2 * 86_400_000, 60, 2);
        sessions::start(
            &mut db,
            NewSession {
                intention: "x".into(),
                planned_minutes: 30,
                ..Default::default()
            },
            T0,
            &Utc,
        )
        .unwrap();
        sessions::record_distraction(&mut db, "", T0 + 60_000, &Utc).unwrap();
        sessions::record_distraction(&mut db, "", T0 + 120_000, &Utc).unwrap();
        sessions::end(&mut db, true, T0 + 600_000).unwrap();

        let r = load(&mut db, T0 + 3_600_000, &Utc).unwrap();
        assert_eq!(r.week.start, "2026-11-30");
        assert_eq!(r.week.total_minutes, 180);
        assert_eq!(r.best.unwrap().meta.id, a);
        assert_eq!(r.worst.unwrap().meta.id, c);
        assert_eq!((r.abandoned, r.unlogged), (1, 1));
        assert_eq!(r.distractions.total, 2);
        assert_eq!(r.distractions.by_day[5], 2);
        assert_eq!(r.distractions.by_hour[10], 2);
        assert_eq!(r.distractions.sessions_with_urges, 1);
        assert_eq!(r.distraction_notes, vec!["phone".to_string()]);
        assert_eq!(r.next_week_start, "2026-12-07");
        assert_eq!(r.next_week.len(), 7);
    }

    #[test]
    fn completing_sets_next_weeks_target_and_keeps_history() {
        let mut db = Db::open_in_memory().unwrap();
        let input = ReviewInput {
            week_start: "2026-11-30".into(),
            went_well: "Mornings".into(),
            to_change: "Phone out of the room".into(),
            next_target_minutes: Some(720),
        };
        save(&mut db, input.clone(), false, T0, &Utc).unwrap();
        assert!(!done_for_week(&db, d("2026-11-30")).unwrap());
        save(&mut db, input, true, T0 + 1000, &Utc).unwrap();
        assert!(done_for_week(&db, d("2026-11-30")).unwrap());
        let targets = scoreboard::targets(db.conn()).unwrap();
        assert_eq!(score::target_for(d("2026-12-07"), &targets), 720);
        assert_eq!(
            score::target_for(d("2026-11-30"), &targets),
            score::DEFAULT_TARGET_MINUTES
        );
        let r = load(&mut db, T0, &Utc).unwrap();
        assert_eq!(r.history.len(), 1);
        assert_eq!(r.review.unwrap().to_change, "Phone out of the room");
    }
}
