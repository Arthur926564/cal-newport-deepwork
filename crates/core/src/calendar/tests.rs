use chrono::Utc;

use super::*;
use crate::planner::{self, recurring, BlockKind, DayPlan, Draft};

/// Saturday 2026-12-05 00:00 UTC. The app's zone is UTC here, and the files use floating
/// times, so what you read is what you get.
const SAT: i64 = 1_796_428_800_000;
const HOUR: i64 = 3_600_000;
const DAY: i64 = 24 * HOUR;
/// Saturday morning: the timetable is imported ahead of term.
const NOW: i64 = SAT + 10 * HOUR;
const MON1: &str = "2026-12-07";
const TUE1: &str = "2026-12-08";
const WED1: &str = "2026-12-09";
const THU1: &str = "2026-12-10";
const MON2: &str = "2026-12-14";
const MON3: &str = "2026-12-21";

/// `min` minutes into the day `days` after Saturday 5 December.
fn at(days: i64, min: i64) -> i64 {
    SAT + days * DAY + min * 60_000
}

fn ics(name: &str, events: &[String]) -> String {
    let mut out = format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nX-WR-CALNAME:{name}\r\n");
    for e in events {
        out += e;
    }
    out + "END:VCALENDAR\r\n"
}

/// A floating event: `start`/`end` as "20261207T091500"; `extra` adds lines (RRULE…).
fn ev(uid: &str, summary: &str, start: &str, end: &str, extra: &str) -> String {
    format!(
        "BEGIN:VEVENT\r\nUID:{uid}\r\nDTSTART:{start}\r\nDTEND:{end}\r\nSUMMARY:{summary}\r\n{extra}END:VEVENT\r\n"
    )
}

/// Algorithms, Mondays 09:15–11:00 for three weeks, in BC 01.
fn algorithms(start: &str, end: &str) -> String {
    ev(
        "algo",
        "Algorithms",
        start,
        end,
        "LOCATION:BC 01\r\nRRULE:FREQ=WEEKLY;COUNT=3\r\n",
    )
}

fn plan(db: &Db, date: &str, now: i64) -> DayPlan {
    planner::load(db, Some(date), None, now, &Utc).unwrap()
}

/// (title, start, end, from an event) for each block of a day.
fn summary(db: &Db, date: &str, now: i64) -> Vec<(String, i64, i64, bool)> {
    plan(db, date, now)
        .blocks
        .iter()
        .map(|b| {
            (
                b.title.clone(),
                b.start_min,
                b.end_min,
                b.event_id.is_some(),
            )
        })
        .collect()
}

fn line(title: &str, start: i64, end: i64) -> (String, i64, i64, bool) {
    (title.into(), start, end, true)
}

fn drafts(p: &DayPlan) -> Vec<Draft> {
    p.blocks
        .iter()
        .map(|b| Draft {
            id: Some(b.id.clone()),
            key: Some(b.key.clone()),
            kind: b.kind,
            title: b.title.clone(),
            start_min: b.start_min,
            end_min: b.end_min,
            recurring_id: None,
            event_id: None,
        })
        .collect()
}

fn deep(title: &str, start: i64, end: i64) -> Draft {
    Draft {
        id: None,
        key: None,
        kind: BlockKind::Deep,
        title: title.into(),
        start_min: start,
        end_min: end,
        recurring_id: None,
        event_id: None,
    }
}

const ALGO: (&str, &str) = ("20261207T091500", "20261207T110000");

#[test]
fn a_new_timetable_fills_new_days_and_planned_ones_without_a_replan() {
    let mut db = Db::open_in_memory().unwrap();
    planner::save(&mut db, MON2, vec![deep("Thesis", 540, 660)], NOW, &Utc).unwrap();
    let file = ics("Autumn 2026", &[algorithms(ALGO.0, ALGO.1)]);

    let p = preview(&db, &file, "autumn.ics", None, NOW, &Utc).unwrap();
    assert_eq!(p.name, "Autumn 2026");
    assert_eq!(p.total, 3);
    assert_eq!(p.change, None);
    assert_eq!(
        p.groups,
        vec![Group {
            weekday: 1,
            start_min: 555,
            end_min: 660,
            title: "Algorithms · BC 01".into(),
            count: 3
        }]
    );
    // A preview writes nothing.
    assert!(list(&db, NOW, &Utc).unwrap().is_empty());

    let r = import(&mut db, &file, "autumn.ics", None, NOW, &Utc).unwrap();
    assert_eq!(
        r.change,
        Change {
            added: 3,
            removed: 0,
            changed: 0
        }
    );
    assert_eq!(r.calendar.upcoming, 3);
    assert_eq!(r.calendar.file_name, "autumn.ics");

    // An unplanned day gets it when first opened.
    assert_eq!(
        summary(&db, MON1, NOW),
        vec![line("Algorithms · BC 01", 555, 660)]
    );
    // A planned day gets it next to your deep block: commitments may overlap.
    let monday = plan(&db, MON2, NOW);
    assert_eq!(monday.revision_number, 1, "never a re-plan");
    assert_eq!(
        summary(&db, MON2, NOW),
        vec![
            ("Thesis".into(), 540, 660, false),
            line("Algorithms · BC 01", 555, 660)
        ]
    );
    // Days with nothing on aren't planned by opening them.
    assert!(plan(&db, TUE1, NOW).revisions.is_empty());
}

#[test]
fn an_update_moves_renames_removes_and_adds_but_keeps_what_you_changed() {
    let mut db = Db::open_in_memory().unwrap();
    let a = ics(
        "Autumn",
        &[
            algorithms(ALGO.0, ALGO.1),
            ev("lab", "Lab", "20261208T140000", "20261208T160000", ""),
            ev("sem", "Seminar", "20261209T100000", "20261209T110000", ""),
        ],
    );
    let cal = import(&mut db, &a, "a.ics", None, NOW, &Utc)
        .unwrap()
        .calendar;
    for day in [MON1, TUE1, WED1, MON2, MON3] {
        plan(&db, day, NOW);
    }
    // You rename one Monday's copy, and delete the seminar's.
    let mut monday = drafts(&plan(&db, MON2, NOW));
    monday[0].title = "Algorithms (skipping)".into();
    planner::save(&mut db, MON2, monday, NOW, &Utc).unwrap();
    planner::save(&mut db, WED1, vec![], NOW, &Utc).unwrap();

    // The new term file: Algorithms an hour later (new occurrence keys), no lab, the seminar
    // in a room now, and an exam.
    let b = ics(
        "Autumn",
        &[
            algorithms("20261207T101500", "20261207T120000"),
            ev(
                "sem",
                "Seminar",
                "20261209T100000",
                "20261209T110000",
                "LOCATION:CM 2\r\n",
            ),
            ev("exam", "Exam", "20261210T080000", "20261210T100000", ""),
        ],
    );
    let p = preview(&db, &b, "b.ics", Some(&cal.id), NOW, &Utc).unwrap();
    let expected = Change {
        added: 1,
        removed: 1,
        changed: 4,
    };
    assert_eq!(p.change, Some(expected.clone()));
    let r = import(&mut db, &b, "b.ics", Some(&cal.id), NOW, &Utc).unwrap();
    assert_eq!(r.change, expected, "the preview said what happens");
    assert_eq!(r.calendar.upcoming, 5);

    assert_eq!(
        summary(&db, MON1, NOW),
        vec![line("Algorithms · BC 01", 615, 720)]
    );
    assert_eq!(
        summary(&db, MON2, NOW),
        vec![line("Algorithms (skipping)", 555, 660)],
        "your edit stays"
    );
    assert_eq!(
        summary(&db, MON3, NOW),
        vec![line("Algorithms · BC 01", 615, 720)]
    );
    assert!(summary(&db, TUE1, NOW).is_empty(), "the lab went");
    assert!(
        summary(&db, WED1, NOW).is_empty(),
        "you deleted it: it stays deleted"
    );
    assert_eq!(summary(&db, THU1, NOW), vec![line("Exam", 480, 600)]);
    assert_eq!(plan(&db, MON1, NOW).revision_number, 1, "never a re-plan");
}

#[test]
fn the_past_started_blocks_and_replanned_time_stay_as_they_were() {
    let mut db = Db::open_in_memory().unwrap();
    let a = ics(
        "T",
        &[
            ev(
                "sat",
                "Saturday class",
                "20261205T080000",
                "20261205T090000",
                "",
            ),
            algorithms(ALGO.0, ALGO.1),
            ev("pm", "Afternoon", "20261207T140000", "20261207T150000", ""),
        ],
    );
    let cal = import(&mut db, &a, "t.ics", None, NOW, &Utc)
        .unwrap()
        .calendar;
    assert_eq!(
        summary(&db, "2026-12-05", NOW).len(),
        1,
        "today, earlier: added"
    );
    plan(&db, MON1, NOW);
    plan(&db, MON2, NOW);

    // Monday 09:30: Algorithms has started. A re-plan at 12:00 locks the morning.
    let noon = at(2, 12 * 60);
    planner::replan(&mut db, noon, &Utc).unwrap();
    let later = at(2, 12 * 60 + 30);
    // The updated file drops everything.
    let empty = ics("T", &[]);
    let r = import(&mut db, &empty, "t.ics", Some(&cal.id), later, &Utc).unwrap();
    assert_eq!(
        r.change.removed, 4,
        "from today on: three Algorithms and the afternoon"
    );
    assert_eq!(
        summary(&db, MON1, later),
        vec![("Algorithms · BC 01".into(), 555, 660, false)],
        "before the re-plan point: kept, now an ordinary block; the afternoon, ahead: gone"
    );
    assert!(summary(&db, MON2, later).is_empty());
    assert_eq!(
        summary(&db, "2026-12-05", later),
        vec![line("Saturday class", 480, 540)],
        "the past"
    );
}

#[test]
fn removing_a_timetable_from_today_on() {
    let mut db = Db::open_in_memory().unwrap();
    let file = ics("T", &[algorithms(ALGO.0, ALGO.1)]);
    let cal = import(&mut db, &file, "t.ics", None, NOW, &Utc)
        .unwrap()
        .calendar;
    plan(&db, MON1, NOW);
    plan(&db, MON2, NOW);
    let mut monday = drafts(&plan(&db, MON2, NOW));
    monday[0].start_min = 560;
    planner::save(&mut db, MON2, monday, NOW, &Utc).unwrap();

    remove(&mut db, &cal.id, NOW, &Utc).unwrap();
    assert!(list(&db, NOW, &Utc).unwrap().is_empty());
    assert!(summary(&db, MON1, NOW).is_empty());
    assert_eq!(summary(&db, MON2, NOW)[0].1, 560, "moved by you: kept");
    assert!(!summary(&db, MON2, NOW)[0].3, "now an ordinary block");
    assert!(
        summary(&db, MON3, NOW).is_empty(),
        "not planned yet: never added"
    );
}

#[test]
fn new_uids_for_the_same_lectures_change_nothing() {
    let mut db = Db::open_in_memory().unwrap();
    let file = |uid: &str| {
        ics(
            "T",
            &[ev(
                uid,
                "Physics",
                "20261207T130000",
                "20261207T150000",
                "RRULE:FREQ=WEEKLY;COUNT=2\r\n",
            )],
        )
    };
    let cal = import(&mut db, &file("x1"), "t.ics", None, NOW, &Utc)
        .unwrap()
        .calendar;
    plan(&db, MON1, NOW);
    let before = plan(&db, MON1, NOW).blocks[0].clone();
    let p = preview(&db, &file("y2"), "t.ics", Some(&cal.id), NOW, &Utc).unwrap();
    assert_eq!(p.change, Some(Change::default()));
    import(&mut db, &file("y2"), "t.ics", Some(&cal.id), NOW, &Utc).unwrap();
    let after = plan(&db, MON1, NOW).blocks[0].clone();
    assert_eq!((after.id, after.event_id), (before.id, before.event_id));
    // A second update with the same file finds them by the new UIDs.
    let r = import(&mut db, &file("y2"), "t.ics", Some(&cal.id), NOW, &Utc).unwrap();
    assert_eq!(r.change, Change::default());
}

#[test]
fn late_lectures_belong_to_the_evening_before_and_too_long_ones_are_left_out() {
    let mut db = Db::open_in_memory().unwrap();
    // The day starts at 04:00 by default.
    let file = ics(
        "T",
        &[
            ev(
                "late",
                "Observatory",
                "20261208T003000",
                "20261208T013000",
                "",
            ),
            ev(
                "night",
                "Night shift",
                "20261209T030000",
                "20261209T050000",
                "",
            ),
        ],
    );
    let p = preview(&db, &file, "t.ics", None, NOW, &Utc).unwrap();
    assert_eq!(p.total, 1);
    assert_eq!(p.skipped.too_long, 1);
    assert_eq!(p.groups[0].weekday, 1, "Monday's plan");
    import(&mut db, &file, "t.ics", None, NOW, &Utc).unwrap();
    assert_eq!(
        summary(&db, MON1, NOW),
        vec![line("Observatory", 1470, 1530)]
    );
}

#[test]
fn a_timetable_block_doesnt_become_a_weekly_rule() {
    let mut db = Db::open_in_memory().unwrap();
    let file = ics("T", &[algorithms(ALGO.0, ALGO.1)]);
    import(&mut db, &file, "t.ics", None, NOW, &Utc).unwrap();
    let block = plan(&db, MON1, NOW).blocks[0].id.clone();
    let repeat = recurring::Repeat {
        weekdays: vec![1],
        ends_on: None,
    };
    let err = recurring::create(&mut db, MON1, &block, repeat, NOW, &Utc).unwrap_err();
    assert!(err.to_string().contains("timetable"));
}

#[test]
fn files_that_arent_timetables_are_refused() {
    let mut db = Db::open_in_memory().unwrap();
    let err = import(&mut db, "{\"not\": \"ics\"}", "x.json", None, NOW, &Utc).unwrap_err();
    assert_eq!(err.kind(), "invalid");
    assert!(list(&db, NOW, &Utc).unwrap().is_empty(), "nothing written");
    let named = preview(
        &db,
        &ics("", &[]).replace("X-WR-CALNAME:\r\n", ""),
        "Spring.ics",
        None,
        NOW,
        &Utc,
    )
    .unwrap();
    assert_eq!(named.name, "Spring", "named after the file");
}

#[test]
fn diff_pairs_one_to_one_and_never_guesses() {
    let w = Window::for_day_start(4);
    let e = |uid: &str, occ: &str, start: &str, title: &str| Ev {
        id: None,
        uid: uid.into(),
        occurrence: occ.into(),
        start: events::parse(start).unwrap(),
        end: events::parse(start).unwrap() + chrono::Duration::hours(1),
        title: title.into(),
    };
    let stored = |mut x: Ev, id: &str| {
        x.id = Some(id.into());
        x
    };
    // Two lectures with the same title on one day, both with new UIDs: ambiguous by title,
    // so they're a removal and an addition each, not a guess.
    let old = vec![
        stored(e("a", "1", "2026-12-07T09:00", "Lab"), "o1"),
        stored(e("b", "2", "2026-12-07T14:00", "Lab"), "o2"),
    ];
    let new = vec![
        e("c", "3", "2026-12-07T10:00", "Lab"),
        e("d", "4", "2026-12-07T15:00", "Lab"),
    ];
    let pairs = diff(old, new, w);
    assert_eq!(
        count(&pairs),
        Change {
            added: 2,
            removed: 2,
            changed: 0
        }
    );
}
