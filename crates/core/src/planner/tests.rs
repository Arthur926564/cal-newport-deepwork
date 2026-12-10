use chrono::Utc;

use super::*;

/// 2026-12-05 00:00 UTC.
const MIDNIGHT: i64 = 1_796_428_800_000;
const DATE: &str = "2026-12-05";

fn at(min: i64) -> i64 {
    MIDNIGHT + min * 60_000
}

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

fn morning(db: &mut Db) {
    save(
        db,
        DATE,
        vec![
            d(BlockKind::Deep, "Write chapter", 540, 660),
            d(BlockKind::Break, "Walk", 660, 690),
            d(BlockKind::Shallow, "Email", 690, 720),
            d(BlockKind::Deep, "Proofs", 780, 900),
        ],
        at(480),
        &Utc,
    )
    .unwrap();
}

#[test]
fn first_save_creates_revision_one_and_edits_in_place() {
    let mut db = Db::open_in_memory().unwrap();
    morning(&mut db);
    let p = load(&db, None, None, at(500), &Utc).unwrap();
    assert_eq!(
        (p.date.as_str(), p.revision_number, p.blocks.len()),
        (DATE, 1, 4)
    );
    assert_eq!(p.now_min, Some(500));
    assert!(p.editable && p.can_replan);
    let mut blocks = drafts(&p);
    blocks[0].title = "Write chapter 3".into();
    blocks.remove(2);
    save(&mut db, DATE, blocks, at(510), &Utc).unwrap();
    let p = load(&db, None, None, at(510), &Utc).unwrap();
    assert_eq!(p.revisions.len(), 1);
    assert_eq!(p.blocks.len(), 3);
    assert_eq!(p.blocks[0].title, "Write chapter 3");
}

#[test]
fn replan_keeps_history_and_locks_the_past() {
    let mut db = Db::open_in_memory().unwrap();
    morning(&mut db);
    assert_eq!(replan(&mut db, at(600), &Utc).unwrap(), 2);
    let p = load(&db, None, None, at(601), &Utc).unwrap();
    assert_eq!(
        (p.revision_number, p.replans_day, p.replans_week),
        (2, 1, 1)
    );
    assert_eq!(p.replan_from, Some(600));
    let spans: Vec<_> = p
        .blocks
        .iter()
        .map(|b| (b.start_min, b.end_min, b.locked))
        .collect();
    assert_eq!(
        spans,
        vec![
            (540, 600, true),
            (600, 660, false),
            (660, 690, false),
            (690, 720, false),
            (780, 900, false)
        ]
    );
    assert_eq!(p.blocks[0].key, p.blocks[1].key);

    // The old revision is intact and read-only.
    let old = load(&db, None, Some(1), at(601), &Utc).unwrap();
    assert_eq!(old.blocks.len(), 4);
    assert!(!old.editable && old.blocks.iter().all(|b| b.locked));

    // Redraw the rest: drop everything after now, add one block.
    let mut blocks = drafts(&p);
    blocks.truncate(1);
    blocks.push(d(BlockKind::Admin, "Sort out the visa", 610, 700));
    save(&mut db, DATE, blocks.clone(), at(605), &Utc).unwrap();
    assert_eq!(
        load(&db, None, None, at(605), &Utc).unwrap().blocks.len(),
        2
    );

    // The locked part cannot change, and nothing may reach back before the re-plan point.
    let mut tampered = blocks.clone();
    tampered[0].start_min = 530;
    assert!(save(&mut db, DATE, tampered, at(606), &Utc).is_err());
    let mut early = blocks.clone();
    early[1].start_min = 590;
    early[0].end_min = 590;
    assert!(save(&mut db, DATE, early, at(606), &Utc).is_err());
    assert!(
        save(&mut db, DATE, vec![], at(606), &Utc).is_err(),
        "cannot delete the past"
    );
}

#[test]
fn past_days_are_read_only_and_future_days_plannable() {
    let mut db = Db::open_in_memory().unwrap();
    morning(&mut db);
    let tomorrow = at(1440 + 600);
    let p = load(&db, Some(DATE), None, tomorrow, &Utc).unwrap();
    assert!(!p.editable && !p.can_replan && p.blocks.iter().all(|b| b.locked));
    assert!(save(&mut db, DATE, vec![], tomorrow, &Utc).is_err());

    save(
        &mut db,
        "2026-12-07",
        vec![d(BlockKind::Deep, "Monday deep", 540, 600)],
        at(600),
        &Utc,
    )
    .unwrap();
    let monday = load(&db, Some("2026-12-07"), None, at(600), &Utc).unwrap();
    assert!(monday.editable && !monday.can_replan);
    assert_eq!(monday.now_min, None);
}

#[test]
fn overlaps_are_rejected() {
    let mut db = Db::open_in_memory().unwrap();
    let bad = vec![
        d(BlockKind::Deep, "a", 540, 600),
        d(BlockKind::Deep, "b", 590, 620),
    ];
    assert!(save(&mut db, DATE, bad, at(480), &Utc).is_err());
}

#[test]
fn late_night_continues_the_same_day() {
    let mut db = Db::open_in_memory().unwrap();
    // 01:30 on the 6th is still the 5th with a 04:00 day start: minute 1530.
    let p = load(&db, None, None, at(1530), &Utc).unwrap();
    assert_eq!((p.date.as_str(), p.now_min), (DATE, Some(1530)));
    assert_eq!((p.window_start, p.window_end), (240, 1680));
    save(
        &mut db,
        DATE,
        vec![d(BlockKind::Shallow, "Late", 1500, 1560)],
        at(1530),
        &Utc,
    )
    .unwrap();
}

#[test]
fn starting_a_deep_block_links_the_session() {
    let mut db = Db::open_in_memory().unwrap();
    morning(&mut db);
    let p = load(&db, None, None, at(560), &Utc).unwrap();
    let walk = &p.blocks[1];
    assert!(
        start_block(&mut db, &walk.id, at(560), &Utc).is_err(),
        "not a deep block"
    );
    let deep = &p.blocks[0];
    let open = start_block(&mut db, &deep.id, at(560), &Utc).unwrap();
    assert_eq!(open.session.intention, "Write chapter");
    assert_eq!(
        open.session.planned_minutes, 100,
        "what remains of the block"
    );
    assert_eq!(
        open.session.plan_block_key.as_deref(),
        Some(deep.key.as_str())
    );

    // The link survives a re-plan through the block key.
    replan(&mut db, at(600), &Utc).unwrap();
    let p = load(&db, None, None, at(601), &Utc).unwrap();
    assert_eq!(p.blocks[0].sessions.len(), 1);
    assert_eq!(p.blocks[1].sessions.len(), 1);
    assert_eq!(p.blocks[0].sessions[0].status, SessionStatus::Running);

    // An old revision's block cannot start a session.
    sessions::end(&mut db, false, at(610)).unwrap();
    let old = load(&db, None, Some(1), at(611), &Utc).unwrap();
    assert!(start_block(&mut db, &old.blocks[3].id, at(611), &Utc).is_err());
}

#[test]
fn a_new_block_resent_without_its_id_is_updated_not_duplicated() {
    let mut db = Db::open_in_memory().unwrap();
    let mut block = d(BlockKind::Deep, "Draft", 540, 600);
    block.key = Some("client-key".into());
    save(&mut db, DATE, vec![block.clone()], at(480), &Utc).unwrap();
    block.title = "Renamed".into();
    save(&mut db, DATE, vec![block], at(481), &Utc).unwrap();
    let p = load(&db, None, None, at(482), &Utc).unwrap();
    assert_eq!(p.blocks.len(), 1);
    assert_eq!(
        (p.blocks[0].title.as_str(), p.blocks[0].key.as_str()),
        ("Renamed", "client-key")
    );
}
