use chrono::Utc;

use super::super::{load, save, start_block, DayPlan};
use super::*;

/// Saturday 2026-12-05 00:00 UTC.
const SAT: i64 = 1_796_428_800_000;
const DAY: i64 = 86_400_000;
/// Tuesdays.
const TUE1: &str = "2026-12-08";
const TUE2: &str = "2026-12-15";
const TUE3: &str = "2026-12-22";
const TUE4: &str = "2026-12-29";

/// `min` minutes into the day `days` after Saturday 5 December.
fn at(days: i64, min: i64) -> i64 {
    SAT + days * DAY + min * 60_000
}

/// Saturday morning: everything below is planned ahead of time.
const NOW: i64 = SAT + 10 * 3_600_000;

fn d(kind: BlockKind, title: &str, start: i64, end: i64) -> Draft {
    Draft {
        id: None,
        key: None,
        kind,
        title: title.into(),
        start_min: start,
        end_min: end,
        recurring_id: None,
        event_id: None,
    }
}

fn ta() -> Draft {
    d(BlockKind::Commitment, "TA CS-200", 855, 960)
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
            recurring_id: b.recurring_id.clone(),
            event_id: None,
        })
        .collect()
}

fn plan(db: &Db, date: &str, now: i64) -> DayPlan {
    load(db, Some(date), None, now, &Utc).unwrap()
}

/// (title, start, end, from a rule) for each block of a day.
fn summary(db: &Db, date: &str, now: i64) -> Vec<(String, i64, i64, bool)> {
    plan(db, date, now)
        .blocks
        .iter()
        .map(|b| {
            (
                b.title.clone(),
                b.start_min,
                b.end_min,
                b.recurring_id.is_some(),
            )
        })
        .collect()
}

fn weekly(weekdays: &[u8], ends_on: Option<&str>) -> Repeat {
    Repeat {
        weekdays: weekdays.to_vec(),
        ends_on: ends_on.map(str::to_owned),
    }
}

/// Plan TA on the first Tuesday and make it repeat on Tuesdays until `ends_on`.
fn ta_rule(db: &mut Db, ends_on: Option<&str>) -> RecurringChange {
    save(db, TUE1, vec![ta()], NOW, &Utc).unwrap();
    let id = plan(db, TUE1, NOW).blocks[0].id.clone();
    create(db, TUE1, &id, weekly(&[2], ends_on), NOW, &Utc).unwrap()
}

fn rule_id(change: &RecurringChange) -> String {
    change.rule.as_ref().unwrap().id.clone()
}

fn ta_line(start: i64, end: i64) -> (String, i64, i64, bool) {
    ("TA CS-200".into(), start, end, true)
}

#[test]
fn a_rule_fills_matching_days_when_they_are_first_opened() {
    let mut db = Db::open_in_memory().unwrap();
    let change = ta_rule(&mut db, Some(TUE3));
    assert!(change.skipped.is_empty());
    assert_eq!(
        change.rule.as_ref().unwrap().starts_on,
        TUE1,
        "starts on the block's day"
    );

    // The block it came from is the first copy.
    assert_eq!(summary(&db, TUE1, NOW), vec![ta_line(855, 960)]);
    assert_eq!(summary(&db, TUE2, NOW), vec![ta_line(855, 960)]);
    assert_eq!(summary(&db, TUE3, NOW), vec![ta_line(855, 960)]);
    // After the last day, and on other weekdays, nothing; no plan is created either.
    assert!(summary(&db, TUE4, NOW).is_empty());
    assert!(plan(&db, "2026-12-16", NOW).revisions.is_empty());
    // Filling is not a re-plan.
    assert_eq!(plan(&db, TUE2, NOW).revision_number, 1);
    assert_eq!(list(&db).unwrap().len(), 1);
}

#[test]
fn days_already_planned_get_the_block_where_it_fits() {
    let mut db = Db::open_in_memory().unwrap();
    let thesis = d(BlockKind::Deep, "Thesis", 840, 900);
    save(&mut db, TUE2, vec![thesis], NOW, &Utc).unwrap();
    let mail = d(BlockKind::Admin, "Mail", 600, 630);
    save(&mut db, TUE3, vec![mail], NOW, &Utc).unwrap();

    // TA is a commitment: it may overlap Thesis (you choose which one you attend).
    let change = ta_rule(&mut db, None);
    assert!(change.skipped.is_empty());
    assert_eq!(
        summary(&db, TUE2, NOW),
        vec![("Thesis".into(), 840, 900, false), ta_line(855, 960)]
    );
    assert_eq!(
        summary(&db, TUE3, NOW),
        vec![("Mail".into(), 600, 630, false), ta_line(855, 960)]
    );

    // Other kinds still can't overlap each other: a deep rule skips a day where it would.
    let wed = "2026-12-09";
    let next_wed = "2026-12-16";
    let rhythm = d(BlockKind::Deep, "Rhythm", 600, 660);
    save(&mut db, wed, vec![rhythm], NOW, &Utc).unwrap();
    let mail = d(BlockKind::Admin, "Mail", 630, 700);
    save(&mut db, next_wed, vec![mail], NOW, &Utc).unwrap();
    let block = plan(&db, wed, NOW).blocks[0].id.clone();
    let change = create(&mut db, wed, &block, weekly(&[3], None), NOW, &Utc).unwrap();
    assert_eq!(change.skipped, vec![next_wed.to_owned()], "overlaps Mail");
}

#[test]
fn changing_a_rule_moves_the_copies_you_left_alone() {
    let mut db = Db::open_in_memory().unwrap();
    let id = rule_id(&ta_rule(&mut db, None));
    plan(&db, TUE2, NOW);
    // Moved by hand on the third Tuesday: yours now.
    let mut third = drafts(&plan(&db, TUE3, NOW));
    third[0].start_min = 900;
    third[0].end_min = 1005;
    save(&mut db, TUE3, third, NOW, &Utc).unwrap();

    // Earlier on the first Tuesday, then "apply to upcoming".
    let mut first = drafts(&plan(&db, TUE1, NOW));
    first[0].start_min = 795;
    first[0].end_min = 900;
    save(&mut db, TUE1, first.clone(), NOW, &Utc).unwrap();
    let block = first[0].id.clone().unwrap();
    let change = update(&mut db, &id, TUE1, &block, weekly(&[2], None), NOW, &Utc).unwrap();
    assert!(change.skipped.is_empty());

    assert_eq!(summary(&db, TUE1, NOW), vec![ta_line(795, 900)]);
    assert_eq!(summary(&db, TUE2, NOW), vec![ta_line(795, 900)]);
    assert_eq!(summary(&db, TUE3, NOW), vec![ta_line(900, 1005)]);
    // Days opened later use the new times.
    assert_eq!(summary(&db, TUE4, NOW), vec![ta_line(795, 900)]);
}

#[test]
fn editing_a_later_copy_splits_the_rule_from_that_day() {
    let mut db = Db::open_in_memory().unwrap();
    let id = rule_id(&ta_rule(&mut db, Some(TUE4)));
    plan(&db, TUE3, NOW);

    // On the second Tuesday: renamed, then "apply to upcoming".
    let mut second = drafts(&plan(&db, TUE2, NOW));
    second[0].title = "TA CS-200 lab".into();
    save(&mut db, TUE2, second.clone(), NOW, &Utc).unwrap();
    let block = second[0].id.clone().unwrap();
    let change = update(
        &mut db,
        &id,
        TUE2,
        &block,
        weekly(&[2], Some(TUE4)),
        NOW,
        &Utc,
    )
    .unwrap();
    let new = change.rule.unwrap();
    assert_ne!(new.id, id);
    assert_eq!(
        (new.starts_on.as_str(), new.ends_on.as_deref()),
        (TUE2, Some(TUE4))
    );

    // The first Tuesday keeps the old rule, which now ends the day before.
    assert_eq!(summary(&db, TUE1, NOW)[0].0, "TA CS-200");
    let rules = list(&db).unwrap();
    let old = rules.iter().find(|r| r.id == id).unwrap();
    assert_eq!(old.ends_on.as_deref(), Some("2026-12-14"));
    // Planned and unplanned days after it follow the new one.
    assert_eq!(summary(&db, TUE3, NOW)[0].0, "TA CS-200 lab");
    assert_eq!(summary(&db, TUE4, NOW)[0].0, "TA CS-200 lab");
    let linked = plan(&db, TUE3, NOW).blocks[0].recurring_id.clone();
    assert_eq!(linked.as_deref(), Some(new.id.as_str()));
}

#[test]
fn a_copy_deleted_for_one_day_stays_deleted() {
    let mut db = Db::open_in_memory().unwrap();
    let id = rule_id(&ta_rule(&mut db, None));
    plan(&db, TUE2, NOW);
    save(&mut db, TUE2, vec![], NOW, &Utc).unwrap();

    let mut first = drafts(&plan(&db, TUE1, NOW));
    first[0].title = "TA CS-200 exercises".into();
    save(&mut db, TUE1, first.clone(), NOW, &Utc).unwrap();
    let block = first[0].id.clone().unwrap();
    update(&mut db, &id, TUE1, &block, weekly(&[2], None), NOW, &Utc).unwrap();

    assert!(summary(&db, TUE2, NOW).is_empty(), "not brought back");
    assert_eq!(summary(&db, TUE3, NOW)[0].0, "TA CS-200 exercises");
}

#[test]
fn moving_a_rule_to_other_weekdays() {
    let mut db = Db::open_in_memory().unwrap();
    let id = rule_id(&ta_rule(&mut db, None));
    plan(&db, TUE2, NOW);
    let thu = "2026-12-17";
    let mail = d(BlockKind::Admin, "Mail", 600, 630);
    save(&mut db, thu, vec![mail], NOW, &Utc).unwrap();

    let block = plan(&db, TUE1, NOW).blocks[0].id.clone();
    update(&mut db, &id, TUE1, &block, weekly(&[4], None), NOW, &Utc).unwrap();

    assert!(summary(&db, TUE2, NOW).is_empty(), "left Tuesdays");
    assert_eq!(summary(&db, thu, NOW).len(), 2, "joined a planned Thursday");
    assert_eq!(summary(&db, "2026-12-10", NOW), vec![ta_line(855, 960)]);
    assert_eq!(list(&db).unwrap()[0].weekdays, vec![4]);
}

#[test]
fn stopping_keeps_what_already_happened() {
    let mut db = Db::open_in_memory().unwrap();
    let id = rule_id(&ta_rule(&mut db, None));
    plan(&db, TUE2, NOW);
    plan(&db, TUE3, NOW);

    // On the first Tuesday at 17:00, after TA: stop from today.
    let evening = at(3, 17 * 60);
    let change = stop(&mut db, &id, TUE1, evening, &Utc).unwrap();
    assert!(change.rule.is_none(), "stopped on its first day: deleted");
    assert!(list(&db).unwrap().is_empty());
    assert_eq!(summary(&db, TUE1, evening), vec![ta_line(855, 960)]);
    assert!(summary(&db, TUE2, evening).is_empty());
    assert!(summary(&db, TUE3, evening).is_empty());
    assert!(summary(&db, TUE4, evening).is_empty());
}

#[test]
fn this_and_later_removes_that_day_even_if_changed() {
    let mut db = Db::open_in_memory().unwrap();
    let id = rule_id(&ta_rule(&mut db, None));
    let mut second = drafts(&plan(&db, TUE2, NOW));
    second[0].title = "TA, exam prep".into();
    save(&mut db, TUE2, second, NOW, &Utc).unwrap();
    plan(&db, TUE3, NOW);

    let change = stop(&mut db, &id, TUE2, NOW, &Utc).unwrap();
    assert_eq!(change.rule.unwrap().ends_on.as_deref(), Some("2026-12-14"));
    assert_eq!(summary(&db, TUE1, NOW), vec![ta_line(855, 960)]);
    assert!(summary(&db, TUE2, NOW).is_empty());
    assert!(summary(&db, TUE3, NOW).is_empty());
}

#[test]
fn the_past_is_never_filled_or_changed() {
    let mut db = Db::open_in_memory().unwrap();
    let id = rule_id(&ta_rule(&mut db, None));
    // Two weeks later, the second Tuesday was never opened: it stays empty.
    let later = at(14, 10 * 60);
    assert!(summary(&db, TUE2, later).is_empty());
    assert!(plan(&db, TUE2, later).revisions.is_empty());
    // Changing the rule leaves the first Tuesday as it was.
    plan(&db, TUE4, later);
    let mut last = drafts(&plan(&db, TUE4, later));
    last[0].start_min = 795;
    last[0].end_min = 900;
    save(&mut db, TUE4, last.clone(), later, &Utc).unwrap();
    let block = last[0].id.clone().unwrap();
    update(&mut db, &id, TUE4, &block, weekly(&[2], None), later, &Utc).unwrap();
    assert_eq!(summary(&db, TUE1, later), vec![ta_line(855, 960)]);
    // And a past block cannot start a rule.
    let past = plan(&db, TUE1, later).blocks[0].id.clone();
    assert!(create(&mut db, TUE1, &past, weekly(&[2], None), later, &Utc).is_err());
}

#[test]
fn today_only_changes_what_has_not_started() {
    let mut db = Db::open_in_memory().unwrap();
    let id = rule_id(&ta_rule(&mut db, None));
    plan(&db, TUE2, NOW);
    // The second Tuesday at 15:00: today's TA, untouched, is under way.
    let during = at(10, 15 * 60);
    let mut third = drafts(&plan(&db, TUE3, during));
    third[0].title = "TA CS-200 lab".into();
    save(&mut db, TUE3, third.clone(), during, &Utc).unwrap();
    let block = third[0].id.clone().unwrap();
    update(&mut db, &id, TUE3, &block, weekly(&[2], None), during, &Utc).unwrap();
    assert_eq!(
        summary(&db, TUE2, during)[0].0,
        "TA CS-200",
        "started: left alone"
    );
    assert_eq!(summary(&db, TUE4, during)[0].0, "TA CS-200 lab");
}

#[test]
fn a_commitment_and_a_deep_rule_on_the_same_hours_both_land() {
    let mut db = Db::open_in_memory().unwrap();
    ta_rule(&mut db, None);
    plan(&db, TUE2, NOW);
    let wed = "2026-12-09";
    let rhythm = d(BlockKind::Deep, "Rhythm", 840, 960);
    save(&mut db, wed, vec![rhythm], NOW, &Utc).unwrap();
    let block = plan(&db, wed, NOW).blocks[0].id.clone();
    let change = create(&mut db, wed, &block, weekly(&[2, 3], None), NOW, &Utc).unwrap();
    // The planned Tuesday has TA where Rhythm goes: a commitment may overlap it.
    assert!(change.skipped.is_empty());
    let titles = |day| -> Vec<String> { summary(&db, day, NOW).into_iter().map(|b| b.0).collect() };
    assert_eq!(titles(TUE2), vec!["Rhythm", "TA CS-200"]);
    // A new Tuesday, filled from both rules.
    assert_eq!(titles(TUE3), vec!["Rhythm", "TA CS-200"]);
    assert_eq!(titles("2026-12-16"), vec!["Rhythm"]);
}

#[test]
fn rules_are_checked() {
    let mut db = Db::open_in_memory().unwrap();
    save(&mut db, TUE1, vec![ta()], NOW, &Utc).unwrap();
    let block = plan(&db, TUE1, NOW).blocks[0].id.clone();
    let bad = [
        weekly(&[], None),
        weekly(&[8], None),
        weekly(&[2], Some("2026-12-01")),
    ];
    for repeat in bad {
        assert!(create(&mut db, TUE1, &block, repeat, NOW, &Utc).is_err());
    }
    let ok = create(&mut db, TUE1, &block, weekly(&[2, 2], None), NOW, &Utc).unwrap();
    assert_eq!(ok.rule.unwrap().weekdays, vec![2]);
    // A block repeats under one rule only.
    assert!(create(&mut db, TUE1, &block, weekly(&[2], None), NOW, &Utc).is_err());
}

#[test]
fn commitments_never_start_a_session() {
    let mut db = Db::open_in_memory().unwrap();
    let morning = at(3, 8 * 60);
    save(&mut db, TUE1, vec![ta()], morning, &Utc).unwrap();
    let block = plan(&db, TUE1, morning).blocks[0].id.clone();
    let during = at(3, 15 * 60);
    assert!(start_block(&mut db, &block, during, &Utc).is_err());
}

#[test]
fn a_new_block_never_claims_a_rule() {
    let mut db = Db::open_in_memory().unwrap();
    let id = rule_id(&ta_rule(&mut db, None));
    let mut forged = d(BlockKind::Admin, "Mail", 600, 630);
    forged.recurring_id = Some(id);
    let mut blocks = drafts(&plan(&db, TUE2, NOW));
    blocks.push(forged);
    save(&mut db, TUE2, blocks, NOW, &Utc).unwrap();
    let flags: Vec<bool> = summary(&db, TUE2, NOW).into_iter().map(|b| b.3).collect();
    assert_eq!(flags, vec![false, true], "Mail unlinked, TA still linked");
}
