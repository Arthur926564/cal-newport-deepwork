//! Pure calendar logic. A "day" begins at `day_start_hour` local time, so work done at
//! 01:00 still counts towards the previous day.

use chrono::{DateTime, Datelike, Days, NaiveDate, TimeZone, Timelike, Utc, Weekday};

/// The calendar day an instant (UTC epoch ms) belongs to.
pub fn local_date<Tz: TimeZone>(instant_ms: i64, tz: &Tz, day_start_hour: u32) -> NaiveDate {
    let utc: DateTime<Utc> = DateTime::from_timestamp_millis(instant_ms).unwrap_or_default();
    let local = utc.with_timezone(tz).naive_local();
    // Compare wall-clock hours rather than subtracting a duration: stays correct across DST.
    if local.hour() < day_start_hour {
        local.date().pred_opt().unwrap_or_else(|| local.date())
    } else {
        local.date()
    }
}

/// First day of the week containing `date`.
pub fn week_start(date: NaiveDate, first_day: Weekday) -> NaiveDate {
    let back = (date.weekday().num_days_from_monday() + 7 - first_day.num_days_from_monday()) % 7;
    date.checked_sub_days(Days::new(u64::from(back)))
        .unwrap_or(date)
}

/// ISO numbering: 1 = Monday … 7 = Sunday.
pub fn weekday_from_number(n: u8) -> Option<Weekday> {
    Weekday::try_from(n.checked_sub(1)?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono_tz::Europe::Zurich;

    fn ms(rfc3339: &str) -> i64 {
        DateTime::parse_from_rfc3339(rfc3339)
            .unwrap()
            .timestamp_millis()
    }

    fn date(s: &str) -> NaiveDate {
        s.parse().unwrap()
    }

    #[test]
    fn day_rolls_over_at_the_configured_hour() {
        let at = |s| local_date(ms(s), &Zurich, 4);
        assert_eq!(at("2026-03-10T03:59:59+01:00"), date("2026-03-09"));
        assert_eq!(at("2026-03-10T04:00:00+01:00"), date("2026-03-10"));
    }

    #[test]
    fn day_attribution_survives_dst() {
        // Zurich springs forward 02:00 → 03:00 on 2026-03-29.
        let at = |s| local_date(ms(s), &Zurich, 4);
        assert_eq!(at("2026-03-29T03:30:00+02:00"), date("2026-03-28"));
        assert_eq!(at("2026-03-29T04:30:00+02:00"), date("2026-03-29"));
        // Falls back 03:00 → 02:00 on 2026-10-25.
        assert_eq!(at("2026-10-25T03:59:00+01:00"), date("2026-10-24"));
        assert_eq!(at("2026-10-25T04:00:00+01:00"), date("2026-10-25"));
    }

    #[test]
    fn week_start_for_any_first_day() {
        // 2026-12-05 is a Saturday.
        let d = date("2026-12-05");
        assert_eq!(week_start(d, Weekday::Mon), date("2026-11-30"));
        assert_eq!(week_start(d, Weekday::Sun), date("2026-11-29"));
        assert_eq!(week_start(d, Weekday::Sat), d);
        assert_eq!(
            week_start(date("2027-01-01"), Weekday::Mon),
            date("2026-12-28")
        );
    }

    #[test]
    fn weekday_numbers() {
        assert_eq!(weekday_from_number(1), Some(Weekday::Mon));
        assert_eq!(weekday_from_number(7), Some(Weekday::Sun));
        assert_eq!(weekday_from_number(0), None);
        assert_eq!(weekday_from_number(8), None);
    }
}
