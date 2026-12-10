use super::*;
use chrono_tz::Europe::Zurich;

/// Monday 14 Sep 2026, the first day of term.
fn day(d: &str) -> NaiveDate {
    d.parse().unwrap()
}

fn at(d: &str, h: u32, m: u32) -> NaiveDateTime {
    day(d).and_hms_opt(h, m, 0).unwrap()
}

/// From the start of 14 Sep 2026 for a year, in Zurich.
fn parse_zh(ics: &str) -> Parsed {
    parse(ics, &Zurich, at("2026-09-14", 0, 0), at("2027-09-14", 0, 0)).unwrap()
}

fn cal(events: &str) -> String {
    format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//test//EN\r\nX-WR-CALNAME:Autumn 2026\r\n{events}END:VCALENDAR\r\n"
    )
}

fn starts(p: &Parsed) -> Vec<String> {
    p.occurrences
        .iter()
        .map(|o| format!("{} {}", o.start.format("%a %d %b %H:%M"), o.title))
        .collect()
}

const GOOGLE: &str = "BEGIN:VEVENT\r
UID:algo@uni\r
DTSTART;TZID=Europe/Zurich:20260914T091500\r
DTEND;TZID=Europe/Zurich:20260914T110000\r
RRULE:FREQ=WEEKLY;BYDAY=MO;UNTIL=20261102T081500Z\r
EXDATE;TZID=Europe/Zurich:20260928T091500\r
SUMMARY:Algorithms\r
LOCATION:BC 01\r
END:VEVENT\r
BEGIN:VEVENT\r
UID:algo@uni\r
RECURRENCE-ID;TZID=Europe/Zurich:20261005T091500\r
DTSTART;TZID=Europe/Zurich:20261006T140000\r
DTEND;TZID=Europe/Zurich:20261006T154500\r
SUMMARY:Algorithms (moved)\r
LOCATION:BC 01\r
END:VEVENT\r
BEGIN:VEVENT\r
UID:algo@uni\r
RECURRENCE-ID;TZID=Europe/Zurich:20261012T091500\r
DTSTART;TZID=Europe/Zurich:20261012T091500\r
DTEND;TZID=Europe/Zurich:20261012T110000\r
STATUS:CANCELLED\r
SUMMARY:Algorithms\r
END:VEVENT\r
";

#[test]
fn a_weekly_series_with_an_exception_a_moved_and_a_cancelled_lecture() {
    let p = parse_zh(&cal(GOOGLE));
    assert_eq!(p.name.as_deref(), Some("Autumn 2026"));
    assert_eq!(
        starts(&p),
        vec![
            "Mon 14 Sep 09:15 Algorithms · BC 01",
            "Mon 21 Sep 09:15 Algorithms · BC 01",
            // 28 Sep excluded; 5 Oct moved to Tuesday; 12 Oct cancelled.
            "Tue 06 Oct 14:00 Algorithms (moved) · BC 01",
            "Mon 19 Oct 09:15 Algorithms · BC 01",
            // After the clock change (25 Oct) still 09:15 local; UNTIL 08:15Z is inclusive.
            "Mon 26 Oct 09:15 Algorithms · BC 01",
            "Mon 02 Nov 09:15 Algorithms · BC 01",
        ]
    );
    let moved = &p.occurrences[2];
    assert_eq!(
        moved.occurrence, "20261005T071500Z",
        "keyed by its original start"
    );
    assert_eq!(moved.end, at("2026-10-06", 15, 45));
    assert_eq!(p.skipped.cancelled, 1);
    assert!(p.warnings.is_empty());
}

#[test]
fn a_university_export_lists_every_lecture_on_its_own() {
    let mut events = String::new();
    for (i, d) in ["20260915", "20260922", "20260929"].iter().enumerate() {
        events += &format!(
            "BEGIN:VEVENT\r\nUID:lecture-{i}@isa\r\nDTSTART:{d}T120000Z\r\nDTEND:{d}T134500Z\r\nSUMMARY:Linear algebra\r\nLOCATION:CE 1 1\r\nEND:VEVENT\r\n"
        );
    }
    let p = parse_zh(&cal(&events));
    // UTC 12:00 is 14:00 in Zurich (summer time).
    assert_eq!(
        starts(&p),
        vec![
            "Tue 15 Sep 14:00 Linear algebra · CE 1 1",
            "Tue 22 Sep 14:00 Linear algebra · CE 1 1",
            "Tue 29 Sep 14:00 Linear algebra · CE 1 1",
        ]
    );
    assert_eq!(p.occurrences[0].end, at("2026-09-15", 15, 45));
}

#[test]
fn outlook_windows_zones_are_read_as_local_time_with_a_warning() {
    let ics = cal("BEGIN:VEVENT\r
UID:ta\r
DTSTART;TZID=\"W. Europe Standard Time\":20260916T141500\r
DTEND;TZID=\"W. Europe Standard Time\":20260916T160000\r
RRULE:FREQ=WEEKLY;COUNT=2\r
SUMMARY:TA CS-200\r
END:VEVENT\r
");
    let p = parse_zh(&ics);
    assert_eq!(
        starts(&p),
        vec!["Wed 16 Sep 14:15 TA CS-200", "Wed 23 Sep 14:15 TA CS-200"]
    );
    assert_eq!(p.warnings.len(), 1);
    assert!(p.warnings[0].contains("W. Europe Standard Time"));
}

#[test]
fn zones_named_by_path_and_floating_times() {
    let ics = cal("BEGIN:VEVENT\r
UID:a\r
DTSTART;TZID=/mozilla.org/20050126_1/Europe/London:20260916T090000\r
DURATION:PT1H30M\r
SUMMARY:Seminar\r
END:VEVENT\r
BEGIN:VEVENT\r
UID:b\r
DTSTART:20260917T080000\r
DTEND:20260917T090000\r
SUMMARY:Floating\r
END:VEVENT\r
");
    let p = parse_zh(&ics);
    // 09:00 London is 10:00 Zurich; a floating time stays as written.
    assert_eq!(
        starts(&p),
        vec!["Wed 16 Sep 10:00 Seminar", "Thu 17 Sep 08:00 Floating"]
    );
    assert_eq!(p.occurrences[0].end, at("2026-09-16", 11, 30));
    assert!(p.warnings.is_empty());
}

#[test]
fn all_day_cancelled_and_endless_events_are_skipped_and_counted() {
    let ics = cal("BEGIN:VEVENT\r
UID:holiday\r
DTSTART;VALUE=DATE:20260921\r
DTEND;VALUE=DATE:20260922\r
SUMMARY:Holiday\r
END:VEVENT\r
BEGIN:VEVENT\r
UID:gone\r
DTSTART:20260921T100000Z\r
DTEND:20260921T110000Z\r
STATUS:CANCELLED\r
SUMMARY:Cancelled\r
END:VEVENT\r
BEGIN:VEVENT\r
UID:point\r
DTSTART:20260921T100000Z\r
SUMMARY:Deadline\r
END:VEVENT\r
BEGIN:VEVENT\r
UID:blip\r
DTSTART:20260921T100000Z\r
DTEND:20260921T100030Z\r
SUMMARY:Blip\r
END:VEVENT\r
");
    let p = parse_zh(&ics);
    assert!(p.occurrences.is_empty());
    assert_eq!(
        p.skipped,
        Skipped {
            all_day: 1,
            cancelled: 1,
            no_length: 2,
            unreadable: 0
        }
    );
}

#[test]
fn open_ended_series_stop_at_the_horizon_and_the_range_is_respected() {
    let ics = cal("BEGIN:VEVENT\r
UID:weekly\r
DTSTART:20260101T090000\r
DTEND:20260101T100000\r
RRULE:FREQ=WEEKLY\r
SUMMARY:Thursday\r
END:VEVENT\r
");
    let p = parse_zh(&ics);
    assert_eq!(p.occurrences.first().unwrap().start, at("2026-09-17", 9, 0));
    assert_eq!(p.occurrences.last().unwrap().start, at("2027-09-09", 9, 0));
    assert_eq!(p.occurrences.len(), 52);
}

#[test]
fn biweekly_and_count() {
    let ics = cal("BEGIN:VEVENT\r
UID:lab\r
DTSTART;TZID=Europe/Zurich:20260915T130000\r
DTEND;TZID=Europe/Zurich:20260915T150000\r
RRULE:FREQ=WEEKLY;INTERVAL=2;COUNT=3\r
SUMMARY:Lab\r
END:VEVENT\r
");
    assert_eq!(
        starts(&parse_zh(&ics)),
        vec![
            "Tue 15 Sep 13:00 Lab",
            "Tue 29 Sep 13:00 Lab",
            "Tue 13 Oct 13:00 Lab"
        ]
    );
}

#[test]
fn until_is_inclusive_as_a_date_an_instant_or_a_wall_time() {
    let series = |dtstart: &str, until: &str| {
        cal(&format!(
            "BEGIN:VEVENT\r\nUID:u\r\nDTSTART{dtstart}\r\nDURATION:PT1H\r\nRRULE:FREQ=DAILY;UNTIL={until}\r\nSUMMARY:S\r\nEND:VEVENT\r\n"
        ))
    };
    // A date: every occurrence on that date.
    let p = parse_zh(&series(";TZID=Europe/Zurich:20260914T180000", "20260916"));
    assert_eq!(p.occurrences.len(), 3);
    // A UTC instant equal to the last start (18:00 Zurich = 16:00Z).
    let p = parse_zh(&series(
        ";TZID=Europe/Zurich:20260914T180000",
        "20260916T160000Z",
    ));
    assert_eq!(p.occurrences.len(), 3);
    let p = parse_zh(&series(
        ";TZID=Europe/Zurich:20260914T180000",
        "20260916T155959Z",
    ));
    assert_eq!(p.occurrences.len(), 2);
    // A floating series with a floating UNTIL: wall time.
    let p = parse_zh(&series(":20260914T180000", "20260916T180000"));
    assert_eq!(p.occurrences.len(), 3);
}

#[test]
fn a_date_valued_exdate_removes_that_day_of_a_timed_series() {
    let ics = cal("BEGIN:VEVENT\r
UID:d\r
DTSTART;TZID=Europe/Zurich:20260914T100000\r
DTEND;TZID=Europe/Zurich:20260914T110000\r
RRULE:FREQ=DAILY;COUNT=3\r
EXDATE;VALUE=DATE:20260915\r
RDATE;TZID=Europe/Zurich:20260920T160000,20260921T160000\r
SUMMARY:Daily\r
END:VEVENT\r
");
    assert_eq!(
        starts(&parse_zh(&ics)),
        vec![
            "Mon 14 Sep 10:00 Daily",
            "Wed 16 Sep 10:00 Daily",
            "Sun 20 Sep 16:00 Daily",
            "Mon 21 Sep 16:00 Daily",
        ]
    );
}

#[test]
fn text_is_unescaped_folded_lines_joined_and_a_bom_ignored() {
    let ics = format!(
        "\u{feff}{}",
        cal("BEGIN:VEVENT\r
UID:t\r
DTSTART:20260914T080000Z\r
DTEND:20260914T090000Z\r
SUMMARY:Signals\\, systems\\nand noise: a very long title that an exporter fol\r
 ded\r
LOCATION:Room \\; 2\r
END:VEVENT\r
")
    );
    let p = parse_zh(&ics);
    assert_eq!(
        p.occurrences[0].title,
        "Signals, systems and noise: a very long title that an exporter folded · Room ; 2"
    );
}

#[test]
fn an_unreadable_rule_skips_one_event_not_the_file() {
    let ics = cal("BEGIN:VEVENT\r
UID:bad\r
DTSTART:20260914T080000Z\r
DTEND:20260914T090000Z\r
RRULE:FREQ=SOMETIMES\r
SUMMARY:Odd\r
END:VEVENT\r
BEGIN:VEVENT\r
UID:good\r
DTSTART:20260915T080000Z\r
DTEND:20260915T090000Z\r
SUMMARY:Fine\r
END:VEVENT\r
");
    let p = parse_zh(&ics);
    assert_eq!(starts(&p), vec!["Tue 15 Sep 10:00 Fine"]);
    assert_eq!(p.skipped.unreadable, 1);
    assert!(p.warnings[0].contains("Odd"));
}

#[test]
fn a_file_that_is_not_a_calendar_or_too_large_is_refused() {
    // Daily for 20 years: over 5,000.
    let range = (at("2026-09-14", 0, 0), at("2046-09-14", 0, 0));
    assert_eq!(
        parse("hello", &Zurich, range.0, range.1),
        Err(ParseError::NotACalendar)
    );
    let ics = cal("BEGIN:VEVENT\r
UID:many\r
DTSTART:20260914T080000Z\r
DTEND:20260914T083000Z\r
RRULE:FREQ=DAILY\r
SUMMARY:Too many\r
END:VEVENT\r
");
    assert_eq!(
        parse(&ics, &Zurich, range.0, range.1),
        Err(ParseError::TooLarge)
    );
}

#[test]
fn durations() {
    assert_eq!(duration("PT1H30M"), Some(Duration::minutes(90)));
    assert_eq!(duration("P1W"), Some(Duration::days(7)));
    assert_eq!(duration("P1DT2H"), Some(Duration::hours(26)));
    assert_eq!(duration("-PT15M"), Some(Duration::minutes(-15)));
    assert_eq!(duration("PT"), Some(Duration::zero()));
    assert_eq!(duration("1H"), None);
    assert_eq!(duration("PT5"), None);
}

#[test]
fn outlook_until_in_utc_keeps_the_last_lecture_and_skipped_series_lose_their_overrides() {
    let ics = cal("BEGIN:VEVENT\r
UID:ta\r
DTSTART;TZID=\"W. Europe Standard Time\":20260916T141500\r
DTEND;TZID=\"W. Europe Standard Time\":20260916T160000\r
RRULE:FREQ=WEEKLY;UNTIL=20260930T121500Z\r
SUMMARY:TA\r
END:VEVENT\r
BEGIN:VEVENT\r
UID:gone\r
DTSTART:20260917T080000Z\r
DTEND:20260917T090000Z\r
RRULE:FREQ=WEEKLY;COUNT=3\r
STATUS:CANCELLED\r
SUMMARY:Gone\r
END:VEVENT\r
BEGIN:VEVENT\r
UID:gone\r
RECURRENCE-ID:20260924T080000Z\r
DTSTART:20260925T080000Z\r
DTEND:20260925T090000Z\r
SUMMARY:Gone (moved)\r
END:VEVENT\r
");
    let p = parse_zh(&ics);
    // 14:15 in Zurich is 12:15Z: the 30 Sep lecture is the last, and kept.
    assert_eq!(
        starts(&p),
        vec![
            "Wed 16 Sep 14:15 TA",
            "Wed 23 Sep 14:15 TA",
            "Wed 30 Sep 14:15 TA"
        ]
    );
}
