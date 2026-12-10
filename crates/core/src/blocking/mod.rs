//! Distraction blocking: the blocklist, and what to enforce right now.
//! Enforcement itself (hosts helper, stopping apps) lives behind interfaces in the shell.

pub mod policy;
pub mod procs;

use chrono::{Datelike, TimeZone, Timelike};
use cloister_blockproto::{expand, normalize_domain};
use serde::Serialize;
use ts_rs::TS;

use crate::db::Db;
use crate::repo::{self, entity, sql_enum, Meta};
use crate::sessions::{self, SessionStatus};
use crate::{settings, shutdown, Error, Result};
use policy::{Decision, Now, SessionState};

sql_enum! {
    #[ts(export)]
    pub enum EntryKind {
        Site = "site",
        App = "app",
    }
}

entity! {
    #[ts(export)]
    pub struct BlockEntry in "blocklist" {
        pub kind: EntryKind,
        pub value: String,
        pub enabled: bool,
    }
}

pub fn list(db: &Db) -> Result<Vec<BlockEntry>> {
    repo::find(db.conn(), "1 ORDER BY kind DESC, value", &[])
}

/// Normalise a site to a host name, an app to its program name.
pub fn normalize(kind: EntryKind, value: &str) -> Result<String> {
    match kind {
        EntryKind::Site => normalize_domain(value).ok_or_else(|| {
            Error::invalid(format!(
                "\"{}\" is not a site name like reddit.com.",
                value.trim()
            ))
        }),
        EntryKind::App => {
            let v = value.trim();
            let name = v.rsplit('/').next().unwrap_or(v).to_owned();
            if name.is_empty() || name.len() > 64 || name.contains(char::is_whitespace) {
                return Err(Error::invalid("Give the app's program name, e.g. discord."));
            }
            Ok(name)
        }
    }
}

pub fn add(db: &mut Db, kind: EntryKind, value: &str, now: i64) -> Result<BlockEntry> {
    let value = normalize(kind, value)?;
    db.transaction(|conn| {
        if repo::find_one::<BlockEntry>(conn, "kind = ?1 AND value = ?2", &[&kind, &value])?
            .is_some()
        {
            return Err(Error::conflict(format!("{value} is already on the list.")));
        }
        let entry = BlockEntry {
            meta: Meta::new(now),
            kind,
            value,
            enabled: true,
        };
        repo::insert(conn, &entry)?;
        Ok(entry)
    })
}

pub fn set_enabled(db: &mut Db, id: &str, enabled: bool, now: i64) -> Result<()> {
    db.transaction(|conn| {
        let mut e: BlockEntry = repo::get(conn, id)?;
        e.enabled = enabled;
        repo::update(conn, &mut e, now)
    })
}

pub fn remove(db: &mut Db, id: &str, now: i64) -> Result<()> {
    db.transaction(|conn| repo::soft_delete::<BlockEntry>(conn, id, now))
}

/// Whether the site-blocking helper can be reached.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Helper {
    Connected,
    /// No helper on this machine (AppImage, built from source).
    NotInstalled,
    /// The helper's systemd unit is installed but not running: one click can turn it on.
    Off,
    /// The helper runs for another account on this machine (it serves one user).
    OtherUser,
    /// Tests and development: actions are only logged.
    DryRun,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StoppedApp {
    pub app: String,
    pub at: i64,
}

/// What is enforced right now, as reported by the shell.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Enforcement {
    pub plan: Plan,
    pub helper: Helper,
    pub sites_blocked: bool,
    pub stopped: Vec<StoppedApp>,
    pub error: Option<String>,
}

/// What the shell should enforce now.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Plan {
    pub decision: Decision,
    /// Host names to block (expanded), empty when inactive.
    pub sites: Vec<String>,
    /// App names to stop, empty when inactive.
    pub apps: Vec<String>,
    pub site_entries: usize,
    pub app_entries: usize,
}

pub fn evaluate<Tz: TimeZone>(db: &Db, now: i64, tz: &Tz) -> Result<Plan> {
    let conn = db.conn();
    let s = settings::load(conn)?;
    let session = match sessions::current(db, now)? {
        None => SessionState::None,
        Some(o) => match o.session.status {
            SessionStatus::Running => SessionState::Running,
            SessionStatus::Paused if o.session.interrupted => SessionState::Interrupted,
            _ => SessionState::Paused,
        },
    };
    let local = chrono::DateTime::from_timestamp_millis(now)
        .unwrap_or_default()
        .with_timezone(tz);
    let today = crate::time::local_date(now, tz, s.day_start_hour).to_string();
    let decision = policy::decide(
        &Now {
            weekday: local.weekday().number_from_monday() as u8,
            minute: local.hour() * 60 + local.minute(),
        },
        session,
        &s.internet_blocks,
        shutdown::done_today(conn, &today)?,
    );
    let entries: Vec<BlockEntry> = list(db)?.into_iter().filter(|e| e.enabled).collect();
    let values = |k: EntryKind| -> Vec<String> {
        entries
            .iter()
            .filter(|e| e.kind == k)
            .map(|e| e.value.clone())
            .collect()
    };
    let (site_list, app_list) = (values(EntryKind::Site), values(EntryKind::App));
    Ok(Plan {
        sites: if decision.active {
            expand(&site_list)
        } else {
            Vec::new()
        },
        apps: if decision.active {
            app_list.clone()
        } else {
            Vec::new()
        },
        site_entries: site_list.len(),
        app_entries: app_list.len(),
        decision,
    })
}

#[cfg(test)]
mod tests {
    use chrono::Utc;

    use super::*;
    use crate::sessions::NewSession;

    /// Monday 2026-11-30 10:00 UTC.
    const MON_10: i64 = 1_796_032_800_000;

    #[test]
    fn list_management_and_normalisation() {
        let mut db = Db::open_in_memory().unwrap();
        add(
            &mut db,
            EntryKind::Site,
            "https://www.reddit.com/r/rust",
            MON_10,
        )
        .unwrap();
        assert!(add(&mut db, EntryKind::Site, "www.reddit.com", MON_10).is_err());
        assert!(add(&mut db, EntryKind::Site, "not a site", MON_10).is_err());
        assert!(add(&mut db, EntryKind::App, "two words", MON_10).is_err());
        let app = add(&mut db, EntryKind::App, "/usr/bin/discord", MON_10).unwrap();
        assert_eq!(app.value, "discord");
        set_enabled(&mut db, &app.meta.id, false, MON_10).unwrap();
        let l = list(&db).unwrap();
        assert_eq!(
            l.iter()
                .map(|e| (e.value.as_str(), e.enabled))
                .collect::<Vec<_>>(),
            [("www.reddit.com", true), ("discord", false)]
        );
        remove(&mut db, &app.meta.id, MON_10).unwrap();
        assert_eq!(list(&db).unwrap().len(), 1);
    }

    #[test]
    fn evaluates_sessions_and_the_schedule() {
        let mut db = Db::open_in_memory().unwrap();
        add(&mut db, EntryKind::Site, "youtube.com", MON_10).unwrap();
        add(&mut db, EntryKind::App, "discord", MON_10).unwrap();
        let idle = evaluate(&db, MON_10, &Utc).unwrap();
        assert!(!idle.decision.active && idle.sites.is_empty() && idle.apps.is_empty());
        assert_eq!((idle.site_entries, idle.app_entries), (1, 1));

        sessions::start(
            &mut db,
            NewSession {
                intention: "x".into(),
                planned_minutes: 30,
                ..Default::default()
            },
            MON_10,
            &Utc,
        )
        .unwrap();
        let busy = evaluate(&db, MON_10 + 1000, &Utc).unwrap();
        assert!(busy.decision.active);
        assert_eq!(
            busy.sites,
            ["m.youtube.com", "www.youtube.com", "youtube.com"]
        );
        assert_eq!(busy.apps, ["discord"]);
        sessions::end(&mut db, false, MON_10 + 2000).unwrap();

        let mut s = settings::load(db.conn()).unwrap();
        s.internet_blocks.enabled = true;
        settings::save(&mut db, &s, MON_10).unwrap();
        let scheduled = evaluate(&db, MON_10 + 3000, &Utc).unwrap();
        assert_eq!(
            scheduled.decision.reason,
            Some(policy::BlockReason::OutsideInternetWindow)
        );
        // 12:45 is inside the default 12:30–13:00 window.
        assert!(
            !evaluate(&db, MON_10 + 165 * 60_000, &Utc)
                .unwrap()
                .decision
                .active
        );
    }
}
