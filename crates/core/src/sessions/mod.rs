//! Deep sessions: `running ⇄ paused → completed | abandoned`.
//!
//! Ending a session and logging it are separate steps. Only logged minutes ever count.

pub mod clock;

use chrono::TimeZone;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::db::Db;
use crate::repo::{self, entity, sql_enum, Meta};
use crate::{settings, time, Error, Result};

sql_enum! {
    #[ts(export)]
    pub enum SessionStatus {
        Running = "running",
        Paused = "paused",
        Completed = "completed",
        Abandoned = "abandoned",
    }
}

entity! {
    #[ts(export)]
    pub struct Session in "sessions" {
        pub intention: String,
        pub location: String,
        pub rules: String,
        pub planned_minutes: i64,
        pub local_date: String,
        pub started_at: i64,
        pub ended_at: Option<i64>,
        pub status: SessionStatus,
        pub last_seen_at: i64,
        /// Set when the app auto-paused because it lost track of time.
        pub interrupted: bool,
        pub end_notified_at: Option<i64>,
        /// Measured focus, fixed when the session ends.
        pub focused_ms: Option<i64>,
        pub logged_at: Option<i64>,
        pub logged_minutes: Option<i64>,
        pub quality: Option<i64>,
        pub accomplished: String,
        pub distraction_notes: String,
        /// The planner block this session was started from.
        pub plan_block_key: Option<String>,
    }
}

entity! {
    #[ts(export)]
    pub struct Pause in "session_pauses" {
        pub session_id: String,
        pub paused_at: i64,
        pub resumed_at: Option<i64>,
    }
}

entity! {
    #[ts(export)]
    pub struct Distraction in "distractions" {
        pub session_id: Option<String>,
        pub occurred_at: i64,
        pub local_date: String,
        pub note: String,
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NewSession {
    pub intention: String,
    pub location: String,
    pub rules: String,
    pub planned_minutes: i64,
    #[serde(default)]
    #[ts(optional)]
    pub plan_block_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SessionLog {
    pub minutes: i64,
    pub quality: i64,
    pub accomplished: String,
    pub distraction_notes: String,
}

/// The open session as of a given instant.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OpenSession {
    pub session: Session,
    pub focused_ms: i64,
    pub as_of: i64,
    pub distraction_count: i64,
}

/// An ended session with what the UI needs to log or review it.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EndedSession {
    pub session: Session,
    pub distraction_count: i64,
    pub max_minutes: i64,
}

fn open_row(conn: &Connection) -> Result<Option<Session>> {
    repo::find_one(conn, "ended_at IS NULL", &[])
}

fn pauses(conn: &Connection, session_id: &str) -> Result<Vec<Pause>> {
    repo::find(conn, "session_id = ?1 ORDER BY paused_at", &[&session_id])
}

fn measure(conn: &Connection, session: &Session, until: i64) -> Result<i64> {
    let spans: Vec<_> = pauses(conn, &session.meta.id)?
        .iter()
        .map(|p| (p.paused_at, p.resumed_at))
        .collect();
    Ok(clock::focused_ms(session.started_at, until, &spans))
}

fn distraction_count(conn: &Connection, session_id: &str) -> Result<i64> {
    Ok(conn.query_row(
        "SELECT count(*) FROM distractions WHERE session_id = ?1 AND deleted_at IS NULL",
        [session_id],
        |r| r.get(0),
    )?)
}

fn view(conn: &Connection, session: Session, now: i64) -> Result<OpenSession> {
    Ok(OpenSession {
        focused_ms: measure(conn, &session, now)?,
        distraction_count: distraction_count(conn, &session.meta.id)?,
        as_of: now,
        session,
    })
}

/// Read the open session without changing anything.
pub fn current(db: &Db, now: i64) -> Result<Option<OpenSession>> {
    open_row(db.conn())?
        .map(|s| view(db.conn(), s, now))
        .transpose()
}

fn pause_at(conn: &Connection, session: &mut Session, at: i64, now: i64) -> Result<()> {
    repo::insert(
        conn,
        &Pause {
            meta: Meta::new(now),
            session_id: session.meta.id.clone(),
            paused_at: at,
            resumed_at: None,
        },
    )?;
    session.status = SessionStatus::Paused;
    repo::update(conn, session, now)
}

/// If a running session has gone silent, pause it back at the last sign of life.
fn reconcile(conn: &Connection, session: &mut Session, now: i64) -> Result<bool> {
    if session.status != SessionStatus::Running || !clock::is_stale(session.last_seen_at, now) {
        return Ok(false);
    }
    session.interrupted = true;
    pause_at(conn, session, session.last_seen_at, now)?;
    Ok(true)
}

/// Load the open session, reconciled, and apply `change` to it atomically.
fn with_open<T>(
    db: &mut Db,
    now: i64,
    change: impl FnOnce(&Connection, Session) -> Result<T>,
) -> Result<T> {
    db.transaction(|conn| {
        let mut session = open_row(conn)?.ok_or_else(|| Error::conflict("No session is open."))?;
        reconcile(conn, &mut session, now)?;
        change(conn, session)
    })
}

pub fn start<Tz: TimeZone>(db: &mut Db, new: NewSession, now: i64, tz: &Tz) -> Result<OpenSession> {
    let intention = new.intention.trim().to_owned();
    if intention.is_empty() {
        return Err(Error::invalid("Write down what you will produce first."));
    }
    if !(1..=720).contains(&new.planned_minutes) {
        return Err(Error::invalid("Plan between 1 and 720 minutes."));
    }
    db.transaction(|conn| {
        if open_row(conn)?.is_some() {
            return Err(Error::conflict("A session is already open. End it first."));
        }
        let day_start = settings::load(conn)?.day_start_hour;
        let session = Session {
            meta: Meta::new(now),
            intention,
            location: new.location.trim().to_owned(),
            rules: new.rules.trim().to_owned(),
            planned_minutes: new.planned_minutes,
            local_date: time::local_date(now, tz, day_start).to_string(),
            started_at: now,
            ended_at: None,
            status: SessionStatus::Running,
            last_seen_at: now,
            interrupted: false,
            end_notified_at: None,
            focused_ms: None,
            logged_at: None,
            logged_minutes: None,
            quality: None,
            accomplished: String::new(),
            distraction_notes: String::new(),
            plan_block_key: new.plan_block_key,
        };
        repo::insert(conn, &session)?;
        view(conn, session, now)
    })
}

pub fn pause(db: &mut Db, now: i64) -> Result<OpenSession> {
    with_open(db, now, |conn, mut session| {
        if session.status == SessionStatus::Running {
            pause_at(conn, &mut session, now, now)?;
        }
        view(conn, session, now)
    })
}

pub fn resume(db: &mut Db, now: i64) -> Result<OpenSession> {
    with_open(db, now, |conn, mut session| {
        if session.status == SessionStatus::Paused {
            for mut p in pauses(conn, &session.meta.id)? {
                if p.resumed_at.is_none() {
                    p.resumed_at = Some(now.max(p.paused_at));
                    repo::update(conn, &mut p, now)?;
                }
            }
            session.status = SessionStatus::Running;
            session.interrupted = false;
            session.last_seen_at = now;
            repo::update(conn, &mut session, now)?;
        }
        view(conn, session, now)
    })
}

pub fn toggle_pause(db: &mut Db, now: i64) -> Result<OpenSession> {
    match current(db, now)? {
        // A silent "running" session is reconciled to paused by `resume`, which then resumes it.
        Some(o)
            if o.session.status == SessionStatus::Running
                && !clock::is_stale(o.session.last_seen_at, now) =>
        {
            pause(db, now)
        }
        _ => resume(db, now),
    }
}

/// Close the open session. `abandoned` records that you gave up on it.
pub fn end(db: &mut Db, abandoned: bool, now: i64) -> Result<EndedSession> {
    with_open(db, now, |conn, mut session| {
        let ended_at = now.max(session.started_at);
        for mut p in pauses(conn, &session.meta.id)? {
            if p.resumed_at.is_none() {
                p.resumed_at = Some(ended_at.max(p.paused_at));
                repo::update(conn, &mut p, now)?;
            }
        }
        session.focused_ms = Some(measure(conn, &session, ended_at)?);
        session.ended_at = Some(ended_at);
        session.status = if abandoned {
            SessionStatus::Abandoned
        } else {
            SessionStatus::Completed
        };
        repo::update(conn, &mut session, now)?;
        ended_view(conn, session)
    })
}

fn ended_view(conn: &Connection, session: Session) -> Result<EndedSession> {
    Ok(EndedSession {
        distraction_count: distraction_count(conn, &session.meta.id)?,
        max_minutes: clock::loggable_minutes(
            session.started_at,
            session.ended_at.unwrap_or(session.started_at),
        ),
        session,
    })
}

/// Write (or correct) the log of an ended session.
pub fn log(db: &mut Db, id: &str, entry: SessionLog, now: i64) -> Result<Session> {
    db.transaction(|conn| {
        let mut session: Session = repo::get(conn, id)?;
        let Some(ended_at) = session.ended_at else {
            return Err(Error::conflict("End the session before logging it."));
        };
        let max = clock::loggable_minutes(session.started_at, ended_at);
        if !(0..=max).contains(&entry.minutes) {
            return Err(Error::invalid(format!(
                "Minutes must be between 0 and {max}, the length of the session."
            )));
        }
        if !(1..=5).contains(&entry.quality) {
            return Err(Error::invalid("Rate the quality from 1 to 5."));
        }
        session.logged_minutes = Some(entry.minutes);
        session.quality = Some(entry.quality);
        session.accomplished = entry.accomplished.trim().to_owned();
        session.distraction_notes = entry.distraction_notes.trim().to_owned();
        session.logged_at = Some(now);
        repo::update(conn, &mut session, now)?;
        Ok(session)
    })
}

/// Ended sessions still waiting for their log, oldest first.
pub fn awaiting_log(db: &Db) -> Result<Vec<EndedSession>> {
    repo::find::<Session>(
        db.conn(),
        "ended_at IS NOT NULL AND logged_at IS NULL ORDER BY started_at",
        &[],
    )?
    .into_iter()
    .map(|s| ended_view(db.conn(), s))
    .collect()
}

/// Most recent ended sessions, newest first.
pub fn recent(db: &Db, limit: i64) -> Result<Vec<Session>> {
    repo::find(
        db.conn(),
        "ended_at IS NOT NULL ORDER BY started_at DESC LIMIT ?1",
        &[&limit],
    )
}

pub fn delete(db: &mut Db, id: &str, now: i64) -> Result<()> {
    db.transaction(|conn| repo::soft_delete::<Session>(conn, id, now))
}

/// Tally one urge, attached to the open session if there is one.
pub fn record_distraction<Tz: TimeZone>(
    db: &mut Db,
    note: &str,
    now: i64,
    tz: &Tz,
) -> Result<Distraction> {
    db.transaction(|conn| {
        let session = open_row(conn)?;
        let day_start = settings::load(conn)?.day_start_hour;
        let distraction = Distraction {
            meta: Meta::new(now),
            session_id: session.map(|s| s.meta.id),
            occurred_at: now,
            local_date: time::local_date(now, tz, day_start).to_string(),
            note: note.trim().to_owned(),
        };
        repo::insert(conn, &distraction)?;
        Ok(distraction)
    })
}

#[derive(Debug)]
pub struct Tick {
    pub open: Option<OpenSession>,
    /// The planned duration was reached just now (reported once per session).
    pub target_reached: bool,
    /// The session was just auto-paused because the app had lost track of time.
    pub interrupted: bool,
}

/// Periodic upkeep, also run at startup: heartbeat, crash/sleep recovery, planned end.
pub fn tick(db: &mut Db, now: i64) -> Result<Tick> {
    db.transaction(|conn| {
        let mut tick = Tick {
            open: None,
            target_reached: false,
            interrupted: false,
        };
        let Some(mut session) = open_row(conn)? else {
            return Ok(tick);
        };
        tick.interrupted = reconcile(conn, &mut session, now)?;
        if session.status == SessionStatus::Running {
            let planned = session.planned_minutes * 60_000;
            tick.target_reached =
                session.end_notified_at.is_none() && measure(conn, &session, now)? >= planned;
            if tick.target_reached {
                session.end_notified_at = Some(now);
            }
            if tick.target_reached || now - session.last_seen_at >= clock::HEARTBEAT_MS {
                session.last_seen_at = now;
                repo::update(conn, &mut session, now)?;
            }
        }
        tick.open = Some(view(conn, session, now)?);
        Ok(tick)
    })
}

#[cfg(test)]
mod tests;
