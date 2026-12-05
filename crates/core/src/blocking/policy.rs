//! Pure decision: should the blocklist be enforced right now, and why.

use serde::Serialize;
use ts_rs::TS;

use crate::settings::{parse_hhmm, InternetSchedule};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum BlockReason {
    DeepSession,
    OutsideInternetWindow,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Decision {
    pub active: bool,
    pub reason: Option<BlockReason>,
    /// When a scheduled block next changes (minutes after local midnight), if today.
    pub changes_at: Option<u32>,
    /// Inside an allowed internet window.
    pub in_window: bool,
}

pub struct Now {
    /// ISO weekday of the wall-clock date, 1 = Monday.
    pub weekday: u8,
    /// Minutes since local midnight, wall clock.
    pub minute: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionState {
    None,
    Running,
    Paused,
    /// Paused because the app lost track of time: not enforced until resumed.
    Interrupted,
}

pub fn decide(
    now: &Now,
    session: SessionState,
    schedule: &InternetSchedule,
    shutdown_done: bool,
) -> Decision {
    if matches!(session, SessionState::Running | SessionState::Paused) {
        return Decision {
            active: true,
            reason: Some(BlockReason::DeepSession),
            changes_at: None,
            in_window: false,
        };
    }
    let idle = Decision {
        active: false,
        reason: None,
        changes_at: None,
        in_window: false,
    };
    if !schedule.enabled || shutdown_done || !schedule.days.contains(&now.weekday) {
        return idle;
    }
    let (Some(from), Some(to)) = (parse_hhmm(&schedule.from), parse_hhmm(&schedule.to)) else {
        return idle;
    };
    if now.minute < from || now.minute >= to {
        return Decision {
            changes_at: (now.minute < from).then_some(from),
            ..idle
        };
    }
    let windows: Vec<(u32, u32)> = schedule
        .allowed
        .iter()
        .filter_map(|w| Some((parse_hhmm(&w.start)?, parse_hhmm(&w.end)?)))
        .collect();
    if let Some(&(_, end)) = windows.iter().find(|(s, e)| (*s..*e).contains(&now.minute)) {
        return Decision {
            in_window: true,
            changes_at: Some(end.min(to)),
            ..idle
        };
    }
    let next_window = windows
        .iter()
        .map(|(s, _)| *s)
        .filter(|s| *s > now.minute)
        .min();
    Decision {
        active: true,
        reason: Some(BlockReason::OutsideInternetWindow),
        changes_at: Some(next_window.unwrap_or(to).min(to)),
        in_window: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::TimeRange;

    fn schedule() -> InternetSchedule {
        InternetSchedule {
            enabled: true,
            days: vec![1, 2, 3, 4, 5],
            from: "08:00".into(),
            to: "18:00".into(),
            allowed: vec![TimeRange {
                start: "12:30".into(),
                end: "13:00".into(),
            }],
        }
    }

    fn at(weekday: u8, h: u32, m: u32) -> Now {
        Now {
            weekday,
            minute: h * 60 + m,
        }
    }

    #[test]
    fn a_deep_session_always_blocks() {
        let off = InternetSchedule::default();
        for s in [SessionState::Running, SessionState::Paused] {
            let d = decide(&at(6, 23, 0), s, &off, true);
            assert_eq!((d.active, d.reason), (true, Some(BlockReason::DeepSession)));
        }
        assert!(!decide(&at(1, 10, 0), SessionState::Interrupted, &off, false).active);
        assert!(!decide(&at(1, 10, 0), SessionState::None, &off, false).active);
    }

    #[test]
    fn outside_windows_the_blocklist_applies() {
        let s = schedule();
        let d = decide(&at(1, 10, 0), SessionState::None, &s, false);
        assert_eq!(
            (d.active, d.reason, d.changes_at),
            (true, Some(BlockReason::OutsideInternetWindow), Some(750))
        );
        let d = decide(&at(1, 12, 45), SessionState::None, &s, false);
        assert_eq!(
            (d.active, d.in_window, d.changes_at),
            (false, true, Some(780))
        );
        let d = decide(&at(1, 13, 0), SessionState::None, &s, false);
        assert_eq!((d.active, d.changes_at), (true, Some(1080)));
    }

    #[test]
    fn schedule_bounds() {
        let s = schedule();
        let early = decide(&at(1, 7, 0), SessionState::None, &s, false);
        assert_eq!((early.active, early.changes_at), (false, Some(480)));
        assert!(!decide(&at(1, 18, 0), SessionState::None, &s, false).active);
        assert!(
            !decide(&at(6, 10, 0), SessionState::None, &s, false).active,
            "weekend"
        );
        assert!(
            !decide(&at(1, 10, 0), SessionState::None, &s, true).active,
            "after shutdown"
        );
        let off = InternetSchedule {
            enabled: false,
            ..s
        };
        assert!(!decide(&at(1, 10, 0), SessionState::None, &off, false).active);
    }
}
