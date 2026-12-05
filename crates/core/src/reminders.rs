//! When to send the only two scheduled notifications: shutdown time and weekly review.

use chrono::{Datelike, NaiveDate, TimeZone};

use crate::db::Db;
use crate::{planner, review, settings, shutdown, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reminder {
    Shutdown,
    WeeklyReview,
}

#[derive(Debug, Clone, Default)]
pub struct Sent {
    pub shutdown: Option<NaiveDate>,
    pub review: Option<NaiveDate>,
}

pub struct Facts {
    pub today: NaiveDate,
    /// Minutes since local midnight of `today` (may exceed 1440 before the day starts).
    pub now_min: i64,
    pub shutdown_min: Option<u32>,
    pub shutdown_done: bool,
    pub review_weekday: u8,
    pub review_min: Option<u32>,
    pub review_done: bool,
}

/// Reminders due now. Each fires at most once per day, and never after the thing is done.
pub fn due(f: &Facts, sent: &Sent) -> Vec<Reminder> {
    let mut out = Vec::new();
    if let Some(at) = f.shutdown_min {
        if f.now_min >= i64::from(at) && !f.shutdown_done && sent.shutdown != Some(f.today) {
            out.push(Reminder::Shutdown);
        }
    }
    if let Some(at) = f.review_min {
        let is_day = f.today.weekday().number_from_monday() == u32::from(f.review_weekday);
        if is_day && f.now_min >= i64::from(at) && !f.review_done && sent.review != Some(f.today) {
            out.push(Reminder::WeeklyReview);
        }
    }
    out
}

/// Reminders due now; records them in `sent` so each fires once a day.
pub fn check<Tz: TimeZone>(db: &Db, now: i64, tz: &Tz, sent: &mut Sent) -> Result<Vec<Reminder>> {
    let conn = db.conn();
    let s = settings::load(conn)?;
    let c = planner::clock(conn, now, tz)?;
    let review_day =
        crate::time::weekday_from_number(s.review_weekday).unwrap_or(chrono::Weekday::Fri);
    let facts = Facts {
        today: c.today,
        now_min: c.now_min,
        shutdown_min: settings::parse_hhmm(&s.shutdown_time),
        shutdown_done: shutdown::done_today(conn, &c.today.to_string())?,
        review_weekday: s.review_weekday,
        review_min: settings::parse_hhmm(&s.review_time),
        review_done: review::done_for_week(
            db,
            review::review_week(c.today, review_day, c.first_day),
        )?,
    };
    let out = due(&facts, sent);
    for r in &out {
        match r {
            Reminder::Shutdown => sent.shutdown = Some(c.today),
            Reminder::WeeklyReview => sent.review = Some(c.today),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(now_min: i64) -> Facts {
        Facts {
            today: "2026-12-04".parse().unwrap(), // a Friday
            now_min,
            shutdown_min: Some(1050),
            shutdown_done: false,
            review_weekday: 5,
            review_min: Some(900),
            review_done: false,
        }
    }

    #[test]
    fn fires_once_after_the_time() {
        let none = Sent::default();
        assert!(due(&facts(800), &none).is_empty());
        assert_eq!(due(&facts(950), &none), vec![Reminder::WeeklyReview]);
        assert_eq!(
            due(&facts(1100), &none),
            vec![Reminder::Shutdown, Reminder::WeeklyReview]
        );
        let sent = Sent {
            shutdown: Some(facts(0).today),
            review: Some(facts(0).today),
        };
        assert!(due(&facts(1100), &sent).is_empty());
    }

    #[test]
    fn check_reads_settings_and_state() {
        use chrono::Utc;
        let mut db = Db::open_in_memory().unwrap();
        // Friday 2026-12-04 18:00 UTC: after both default times (17:30, Fri 15:00).
        let now = 1_796_407_200_000;
        let mut sent = Sent::default();
        assert_eq!(
            check(&db, now, &Utc, &mut sent).unwrap(),
            vec![Reminder::Shutdown, Reminder::WeeklyReview]
        );
        assert!(check(&db, now + 60_000, &Utc, &mut sent)
            .unwrap()
            .is_empty());
        shutdown::complete(&mut db, now, &Utc).unwrap();
        assert!(check(&db, now, &Utc, &mut Sent::default())
            .unwrap()
            .iter()
            .all(|r| *r != Reminder::Shutdown));
    }

    #[test]
    fn respects_done_off_and_the_review_day() {
        let mut f = facts(1100);
        f.shutdown_done = true;
        f.review_done = true;
        assert!(due(&f, &Sent::default()).is_empty());
        let mut f = facts(1100);
        f.shutdown_min = None;
        f.review_weekday = 1;
        assert!(due(&f, &Sent::default()).is_empty());
    }
}
