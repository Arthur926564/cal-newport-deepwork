use chrono::Utc;

use super::*;

const MIN: i64 = 60_000;
const T0: i64 = 1_800_000_000_000;

fn new(minutes: i64) -> NewSession {
    NewSession {
        intention: "Draft section 2".into(),
        planned_minutes: minutes,
        ..NewSession::default()
    }
}

fn entry(minutes: i64) -> SessionLog {
    SessionLog {
        minutes,
        quality: 4,
        accomplished: "done".into(),
        distraction_notes: String::new(),
    }
}

/// Tick every 15 s from `from` to `to`, as the running app would.
fn live(db: &mut Db, from: i64, to: i64) {
    let mut t = from;
    while t <= to {
        tick(db, t).unwrap();
        t += clock::HEARTBEAT_MS;
    }
}

fn db() -> Db {
    Db::open_in_memory().unwrap()
}

#[test]
fn paused_time_is_not_counted() {
    let mut db = db();
    start(&mut db, new(50), T0, &Utc).unwrap();
    live(&mut db, T0, T0 + 10 * MIN);
    pause(&mut db, T0 + 10 * MIN).unwrap();
    live(&mut db, T0 + 10 * MIN, T0 + 25 * MIN);
    resume(&mut db, T0 + 25 * MIN).unwrap();
    live(&mut db, T0 + 25 * MIN, T0 + 30 * MIN);
    let ended = end(&mut db, false, T0 + 30 * MIN).unwrap();
    assert_eq!(ended.session.focused_ms, Some(15 * MIN));
    assert_eq!(ended.session.status, SessionStatus::Completed);
    assert_eq!(ended.max_minutes, 30);
    assert!(current(&db, T0 + 31 * MIN).unwrap().is_none());
}

#[test]
fn only_one_session_may_be_open_even_bypassing_the_service() {
    let mut db = db();
    let first = start(&mut db, new(50), T0, &Utc).unwrap().session;
    assert!(matches!(
        start(&mut db, new(50), T0 + 1, &Utc),
        Err(Error::Conflict(_))
    ));
    let mut twin = first.clone();
    twin.meta = Meta::new(T0 + 2);
    assert!(repo::insert(db.conn(), &twin).is_err(), "unique index");
    end(&mut db, false, T0 + 3).unwrap();
    start(&mut db, new(50), T0 + 4, &Utc).unwrap();
}

#[test]
fn input_is_validated() {
    let mut db = db();
    let mut blank = new(50);
    blank.intention = "  ".into();
    assert!(start(&mut db, blank, T0, &Utc).is_err());
    assert!(start(&mut db, new(0), T0, &Utc).is_err());
    assert!(pause(&mut db, T0).is_err());
}

#[test]
fn logging_requires_an_ended_session_and_honest_numbers() {
    let mut db = db();
    let id = start(&mut db, new(50), T0, &Utc).unwrap().session.meta.id;
    assert!(log(&mut db, &id, entry(1), T0).is_err());
    live(&mut db, T0, T0 + 20 * MIN);
    end(&mut db, false, T0 + 20 * MIN).unwrap();
    assert_eq!(awaiting_log(&db).unwrap().len(), 1);
    assert!(log(&mut db, &id, entry(21), T0 + 21 * MIN).is_err());
    let mut bad = entry(10);
    bad.quality = 6;
    assert!(log(&mut db, &id, bad, T0 + 21 * MIN).is_err());
    let saved = log(&mut db, &id, entry(18), T0 + 21 * MIN).unwrap();
    assert_eq!(saved.logged_minutes, Some(18));
    assert!(awaiting_log(&db).unwrap().is_empty());
}

#[test]
fn abandoned_sessions_keep_their_real_time() {
    let mut db = db();
    start(&mut db, new(90), T0, &Utc).unwrap();
    live(&mut db, T0, T0 + 7 * MIN);
    let ended = end(&mut db, true, T0 + 7 * MIN).unwrap();
    assert_eq!(ended.session.status, SessionStatus::Abandoned);
    assert_eq!(ended.session.focused_ms, Some(7 * MIN));
    assert!(ended.session.logged_minutes.is_none(), "nothing counts yet");
}

#[test]
fn a_crash_does_not_inflate_focus() {
    let mut db = db();
    start(&mut db, new(50), T0, &Utc).unwrap();
    live(&mut db, T0, T0 + 5 * MIN);
    // The app dies and comes back three hours later.
    let back = T0 + 180 * MIN;
    let t = tick(&mut db, back).unwrap();
    assert!(t.interrupted && !t.target_reached);
    let open = t.open.unwrap();
    assert_eq!(open.session.status, SessionStatus::Paused);
    assert!(open.session.interrupted);
    assert_eq!(open.focused_ms, 5 * MIN);
    let resumed = resume(&mut db, back + MIN).unwrap();
    assert_eq!(resumed.focused_ms, 5 * MIN);
    assert!(!resumed.session.interrupted);
}

#[test]
fn ending_right_after_sleep_reconciles_first() {
    let mut db = db();
    start(&mut db, new(50), T0, &Utc).unwrap();
    live(&mut db, T0, T0 + 5 * MIN);
    let ended = end(&mut db, false, T0 + 100 * MIN).unwrap();
    assert_eq!(ended.session.focused_ms, Some(5 * MIN));
    assert_eq!(
        ended.max_minutes, 100,
        "offline work can still be claimed in the log"
    );
}

#[test]
fn toggling_a_stale_session_resumes_it() {
    let mut db = db();
    start(&mut db, new(50), T0, &Utc).unwrap();
    let o = toggle_pause(&mut db, T0 + 60 * MIN).unwrap();
    assert_eq!(o.session.status, SessionStatus::Running);
    assert_eq!(o.focused_ms, 0);
    assert_eq!(
        toggle_pause(&mut db, T0 + 61 * MIN).unwrap().session.status,
        SessionStatus::Paused
    );
}

#[test]
fn planned_end_is_reported_once() {
    let mut db = db();
    start(&mut db, new(2), T0, &Utc).unwrap();
    let mut hits = 0;
    for s in 0..300 {
        hits += i32::from(tick(&mut db, T0 + s * 1000).unwrap().target_reached);
    }
    assert_eq!(hits, 1);
}

#[test]
fn distractions_attach_to_the_open_session() {
    let mut db = db();
    assert!(record_distraction(&mut db, "", T0, &Utc)
        .unwrap()
        .session_id
        .is_none());
    start(&mut db, new(50), T0, &Utc).unwrap();
    record_distraction(&mut db, "news", T0 + 1, &Utc).unwrap();
    record_distraction(&mut db, "", T0 + 2, &Utc).unwrap();
    assert_eq!(current(&db, T0 + 3).unwrap().unwrap().distraction_count, 2);
}

#[test]
fn sessions_count_towards_the_day_they_started() {
    let mut db = db();
    // 02:30 UTC with the default 04:00 day start belongs to the previous day.
    let at = chrono::DateTime::parse_from_rfc3339("2026-12-05T02:30:00Z")
        .unwrap()
        .timestamp_millis();
    let o = start(&mut db, new(50), at, &Utc).unwrap();
    assert_eq!(o.session.local_date, "2026-12-04");
}
