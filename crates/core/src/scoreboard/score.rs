//! Pure scoring: totals, targets, streak and heatmap from logged minutes per day.

use std::collections::BTreeMap;

use chrono::{Days, NaiveDate, Weekday};

use crate::time::week_start;

pub type DailyMinutes = BTreeMap<NaiveDate, i64>;

pub const DEFAULT_TARGET_MINUTES: i64 = 600;
pub const HEATMAP_WEEKS: u64 = 12;

/// Target for the week starting `week`: its own row, else the latest earlier one, else default.
pub fn target_for(week: NaiveDate, targets: &BTreeMap<NaiveDate, i64>) -> i64 {
    targets
        .range(..=week)
        .next_back()
        .map_or(DEFAULT_TARGET_MINUTES, |(_, m)| *m)
}

pub fn days_of_week(week: NaiveDate) -> [NaiveDate; 7] {
    std::array::from_fn(|i| week + Days::new(i as u64))
}

pub fn week_total(daily: &DailyMinutes, week: NaiveDate) -> i64 {
    daily.range(week..week + Days::new(7)).map(|(_, m)| m).sum()
}

/// Consecutive weeks that met their target, ending with the current week if it is already
/// met, otherwise with the week before (an unfinished week does not break the streak).
pub fn week_streak(
    daily: &DailyMinutes,
    targets: &BTreeMap<NaiveDate, i64>,
    today: NaiveDate,
    first_day: Weekday,
) -> u32 {
    let mut week = week_start(today, first_day);
    let met = |w: NaiveDate| week_total(daily, w) >= target_for(w, targets);
    if !met(week) {
        week = week - Days::new(7);
    }
    let Some(first_logged) = daily.keys().next().copied() else {
        return 0;
    };
    let mut streak = 0;
    while week + Days::new(6) >= first_logged && met(week) {
        streak += 1;
        week = week - Days::new(7);
    }
    streak
}

/// Heatmap intensity 0–4 relative to an even share of the weekly target over five days.
pub fn level(minutes: i64, weekly_target: i64) -> u8 {
    if minutes <= 0 {
        return 0;
    }
    let share = (weekly_target as f64 / 5.0).max(1.0);
    match minutes as f64 / share {
        r if r < 0.25 => 1,
        r if r < 0.5 => 2,
        r if r < 1.0 => 3,
        _ => 4,
    }
}

/// The first day shown on a heatmap of `HEATMAP_WEEKS` weeks ending with today's week.
pub fn heatmap_start(today: NaiveDate, first_day: Weekday) -> NaiveDate {
    week_start(today, first_day) - Days::new(7 * (HEATMAP_WEEKS - 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        s.parse().unwrap()
    }

    fn daily(entries: &[(&str, i64)]) -> DailyMinutes {
        entries.iter().map(|(k, v)| (d(k), *v)).collect()
    }

    #[test]
    fn targets_carry_forward_without_rewriting_the_past() {
        let mut t = BTreeMap::new();
        assert_eq!(target_for(d("2026-11-30"), &t), DEFAULT_TARGET_MINUTES);
        t.insert(d("2026-11-16"), 480);
        t.insert(d("2026-11-30"), 720);
        assert_eq!(target_for(d("2026-11-09"), &t), DEFAULT_TARGET_MINUTES);
        assert_eq!(target_for(d("2026-11-23"), &t), 480);
        assert_eq!(target_for(d("2026-11-30"), &t), 720);
        assert_eq!(target_for(d("2026-12-07"), &t), 720);
    }

    #[test]
    fn week_total_respects_boundaries() {
        let m = daily(&[
            ("2026-11-29", 60),
            ("2026-11-30", 90),
            ("2026-12-06", 30),
            ("2026-12-07", 999),
        ]);
        assert_eq!(week_total(&m, d("2026-11-30")), 120);
        // Same data with weeks starting on Sunday.
        assert_eq!(week_total(&m, d("2026-11-29")), 150);
    }

    #[test]
    fn streak_counts_met_weeks_and_tolerates_the_current_one() {
        let mut t = BTreeMap::new();
        t.insert(d("2026-01-05"), 100);
        let m = daily(&[
            ("2026-11-10", 100), // week of 11-09: met
            ("2026-11-17", 50),
            ("2026-11-18", 50),  // week of 11-16: met
            ("2026-11-24", 100), // week of 11-23: met
            ("2026-12-01", 40),  // current week (11-30), not yet met
        ]);
        let today = d("2026-12-05");
        assert_eq!(week_streak(&m, &t, today, Weekday::Mon), 3);

        let mut m2 = m.clone();
        m2.insert(d("2026-12-02"), 60);
        assert_eq!(
            week_streak(&m2, &t, today, Weekday::Mon),
            4,
            "current week counts once met"
        );

        m2.remove(&d("2026-11-24"));
        assert_eq!(
            week_streak(&m2, &t, today, Weekday::Mon),
            1,
            "a missed week breaks it"
        );
        assert_eq!(
            week_streak(&DailyMinutes::new(), &t, today, Weekday::Mon),
            0
        );
    }

    #[test]
    fn levels() {
        assert_eq!(level(0, 600), 0);
        assert_eq!(level(1, 600), 1);
        assert_eq!(level(30, 600), 2);
        assert_eq!(level(119, 600), 3);
        assert_eq!(level(120, 600), 4);
        assert_eq!(level(5, 0), 4, "a zero target cannot divide by zero");
    }

    #[test]
    fn heatmap_spans_twelve_weeks() {
        let start = heatmap_start(d("2026-12-05"), Weekday::Mon);
        assert_eq!(start, d("2026-09-14"));
        assert_eq!(days_of_week(start)[6], d("2026-09-20"));
    }
}
