//! User preferences, stored one row per key so new keys need no migration.

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use crate::db::Db;
use crate::repo::{self, entity, Meta};
use crate::{Error, Result};

entity! {
    pub struct SettingRow in "settings" {
        pub key: String,
        pub value: String,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Settings {
    /// Local hour at which a new day begins.
    pub day_start_hour: u32,
    /// ISO weekday, 1 = Monday.
    pub week_starts_on: u8,
    /// Pre-filled length of a new session.
    pub default_session_minutes: i64,
    /// Global shortcuts in Tauri accelerator syntax; empty disables one.
    pub hotkey_start: String,
    pub hotkey_distraction: String,
    pub hotkey_open: String,
    /// "HH:MM" local time to be reminded to shut down; empty turns the reminder off.
    pub shutdown_time: String,
    /// ISO weekday of the weekly review, 1 = Monday.
    pub review_weekday: u8,
    /// "HH:MM" on the review day for the reminder; empty turns it off.
    pub review_time: String,
    /// Scheduled internet blocks: outside the allowed windows, the blocklist applies.
    pub internet_blocks: InternetSchedule,
    /// Show the small timer window during sessions when the main window is not in front.
    pub mini_window: bool,
    /// Light or dark colours, or follow the system.
    pub theme: Theme,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct InternetSchedule {
    pub enabled: bool,
    /// ISO weekdays the schedule applies on, 1 = Monday.
    pub days: Vec<u8>,
    /// The part of the day the schedule covers, "HH:MM".
    pub from: String,
    pub to: String,
    /// When distractions are allowed.
    pub allowed: Vec<TimeRange>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TimeRange {
    pub start: String,
    pub end: String,
}

impl Default for InternetSchedule {
    fn default() -> Self {
        Self {
            enabled: false,
            days: vec![1, 2, 3, 4, 5],
            from: "08:00".into(),
            to: "18:00".into(),
            allowed: vec![
                TimeRange {
                    start: "12:30".into(),
                    end: "13:00".into(),
                },
                TimeRange {
                    start: "16:30".into(),
                    end: "17:00".into(),
                },
            ],
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            day_start_hour: 4,
            week_starts_on: 1,
            default_session_minutes: 90,
            hotkey_start: "Ctrl+Alt+S".into(),
            hotkey_distraction: "Ctrl+Alt+D".into(),
            hotkey_open: "Ctrl+Alt+O".into(),
            shutdown_time: "17:30".into(),
            review_weekday: 5,
            review_time: "15:00".into(),
            internet_blocks: InternetSchedule::default(),
            mini_window: true,
            theme: Theme::System,
        }
    }
}

impl Settings {
    pub fn validate(&self) -> Result<()> {
        if self.day_start_hour > 12 {
            return Err(Error::invalid(
                "The day must start between 00:00 and 12:00.",
            ));
        }
        if !(1..=7).contains(&self.week_starts_on) {
            return Err(Error::invalid("The week must start on a day from 1 to 7."));
        }
        if !(1..=720).contains(&self.default_session_minutes) {
            return Err(Error::invalid("Sessions last between 1 and 720 minutes."));
        }
        for t in [&self.shutdown_time, &self.review_time] {
            if !t.is_empty() && parse_hhmm(t).is_none() {
                return Err(Error::invalid(format!("\"{t}\" is not a time like 17:30.")));
            }
        }
        let ib = &self.internet_blocks;
        let range = |a: &str, b: &str| match (parse_hhmm(a), parse_hhmm(b)) {
            (Some(x), Some(y)) if x < y => Ok(()),
            _ => Err(Error::invalid(format!(
                "{a}–{b} is not a valid time range."
            ))),
        };
        range(&ib.from, &ib.to)?;
        for w in &ib.allowed {
            range(&w.start, &w.end)?;
        }
        if ib.days.iter().any(|d| !(1..=7).contains(d)) {
            return Err(Error::invalid("Internet block days must be from 1 to 7."));
        }
        if !(1..=7).contains(&self.review_weekday) {
            return Err(Error::invalid("The review day must be from 1 to 7."));
        }
        let keys = [
            &self.hotkey_start,
            &self.hotkey_distraction,
            &self.hotkey_open,
        ];
        let used: Vec<_> = keys.iter().filter(|k| !k.trim().is_empty()).collect();
        if (1..used.len()).any(|i| used[..i].contains(&used[i])) {
            return Err(Error::invalid("Each shortcut must be different."));
        }
        Ok(())
    }
}

/// Minutes after midnight for "HH:MM".
pub fn parse_hhmm(text: &str) -> Option<u32> {
    let (h, m) = text.trim().split_once(':')?;
    let (h, m): (u32, u32) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60 && text.trim().len() == 5).then_some(h * 60 + m)
}

fn as_map(settings: &Settings) -> Result<Map<String, Value>> {
    match serde_json::to_value(settings)? {
        Value::Object(map) => Ok(map),
        _ => Err(Error::invalid("settings must serialise to an object")),
    }
}

/// Stored values over defaults. Unknown or malformed rows are ignored, never fatal.
pub fn load(conn: &Connection) -> Result<Settings> {
    let mut map = as_map(&Settings::default())?;
    for row in repo::find::<SettingRow>(conn, "", &[])? {
        if !map.contains_key(&row.key) {
            continue;
        }
        let mut candidate = map.clone();
        candidate.insert(row.key, serde_json::from_str(&row.value)?);
        if serde_json::from_value::<Settings>(Value::Object(candidate.clone())).is_ok() {
            map = candidate;
        }
    }
    Ok(serde_json::from_value(Value::Object(map))?)
}

pub fn save(db: &mut Db, settings: &Settings, now: i64) -> Result<()> {
    settings.validate()?;
    db.transaction(|conn| {
        let current = as_map(&load(conn)?)?;
        for (key, value) in as_map(settings)? {
            if current.get(&key) == Some(&value) {
                continue;
            }
            let value = value.to_string();
            match repo::find_one::<SettingRow>(conn, "key = ?1", &[&key])? {
                Some(mut row) => {
                    row.value = value;
                    repo::update(conn, &mut row, now)?;
                }
                None => repo::insert(
                    conn,
                    &SettingRow {
                        meta: Meta::new(now),
                        key,
                        value,
                    },
                )?,
            }
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_then_round_trip() {
        let mut db = Db::open_in_memory().unwrap();
        assert_eq!(load(db.conn()).unwrap(), Settings::default());

        let wanted = Settings {
            day_start_hour: 6,
            week_starts_on: 7,
            hotkey_open: String::new(),
            theme: Theme::Dark,
            ..Settings::default()
        };
        save(&mut db, &wanted, 10).unwrap();
        assert_eq!(load(db.conn()).unwrap(), wanted);
        let stored = repo::find_one::<SettingRow>(db.conn(), "key = 'theme'", &[]).unwrap();
        assert_eq!(stored.unwrap().value, "\"dark\"");
    }

    #[test]
    fn only_changed_keys_are_written() {
        let mut db = Db::open_in_memory().unwrap();
        let s = Settings {
            day_start_hour: 6,
            ..Settings::default()
        };
        save(&mut db, &s, 10).unwrap();
        save(&mut db, &s, 20).unwrap();
        let rows = repo::find::<SettingRow>(db.conn(), "", &[]).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].meta.updated_at, 10);
    }

    #[test]
    fn invalid_values_are_rejected_and_bad_rows_ignored() {
        let mut db = Db::open_in_memory().unwrap();
        let bad = Settings {
            day_start_hour: 20,
            ..Settings::default()
        };
        assert!(save(&mut db, &bad, 1).is_err());
        let clash = Settings {
            hotkey_open: "Ctrl+Alt+S".into(),
            ..Settings::default()
        };
        assert!(save(&mut db, &clash, 1).is_err());
        let bad_time = Settings {
            shutdown_time: "5pm".into(),
            ..Settings::default()
        };
        assert!(save(&mut db, &bad_time, 1).is_err());
        assert_eq!(parse_hhmm("17:30"), Some(1050));
        assert_eq!(parse_hhmm("7:30"), None);
        assert_eq!(parse_hhmm("24:00"), None);

        repo::insert(
            db.conn(),
            &SettingRow {
                meta: Meta::new(1),
                key: "dayStartHour".into(),
                value: "\"noon\"".into(),
            },
        )
        .unwrap();
        assert_eq!(load(db.conn()).unwrap(), Settings::default());
    }
}
