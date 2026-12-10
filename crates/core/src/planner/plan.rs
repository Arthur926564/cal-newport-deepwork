//! Pure plan rules: validation, locking and re-planning. Times are minutes from local
//! midnight of the plan's date; a day runs from `day_start` to `day_start + 1440`.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::repo::sql_enum;

sql_enum! {
    #[ts(export)]
    pub enum BlockKind {
        Deep = "deep",
        Shallow = "shallow",
        Break = "break",
        Admin = "admin",
        /// Fixed commitments: lectures, TA hours, meetings. Never deep, never a session.
        Commitment = "commitment",
    }
}

/// A block as the planner reasons about it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Draft {
    /// Present for a block that already exists in the revision being edited.
    #[ts(optional)]
    pub id: Option<String>,
    #[ts(optional)]
    pub key: Option<String>,
    pub kind: BlockKind,
    pub title: String,
    pub start_min: i64,
    pub end_min: i64,
    /// The weekly rule this block was copied from, if any. Kept by the backend: a block
    /// sent without it keeps the link it already had.
    #[ts(optional)]
    #[serde(default)]
    pub recurring_id: Option<String>,
    /// The imported timetable event this block was copied from, if any (D29). Kept by the
    /// backend like `recurring_id`.
    #[ts(optional)]
    #[serde(default)]
    pub event_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Window {
    pub start: i64,
    pub end: i64,
}

impl Window {
    pub fn for_day_start(day_start_hour: u32) -> Self {
        let start = i64::from(day_start_hour) * 60;
        Self {
            start,
            end: start + 1440,
        }
    }
}

/// Blocks must sit inside the day and have positive length. Deep, shallow, admin and break
/// blocks can't overlap each other; commitments (a lecture, an imported event) may overlap
/// anything, since they are fixed and you choose which one you attend (D29).
pub fn validate(blocks: &[Draft], window: Window) -> Result<(), String> {
    let mut sorted: Vec<&Draft> = blocks.iter().collect();
    sorted.sort_by_key(|b| b.start_min);
    for b in &sorted {
        if b.start_min >= b.end_min {
            return Err(format!("\"{}\" must end after it starts.", label(b)));
        }
        if b.start_min < window.start || b.end_min > window.end {
            return Err(format!("\"{}\" falls outside the day.", label(b)));
        }
    }
    sorted.retain(|b| b.kind != BlockKind::Commitment);
    for pair in sorted.windows(2) {
        if pair[1].start_min < pair[0].end_min {
            return Err(format!(
                "\"{}\" overlaps \"{}\".",
                label(pair[0]),
                label(pair[1])
            ));
        }
    }
    Ok(())
}

fn label(b: &Draft) -> &str {
    if b.title.trim().is_empty() {
        b.kind.as_str()
    } else {
        b.title.trim()
    }
}

/// Split a revision's blocks at `now` for a re-plan. Returns `(kept, to_redraw)`:
/// blocks over before `now` are kept as they were, a block in progress is cut in two
/// (both halves keep its key), later blocks are copied for redrawing.
pub fn replan(blocks: &[Draft], now: i64) -> (Vec<Draft>, Vec<Draft>) {
    let mut kept = Vec::new();
    let mut redraw = Vec::new();
    for b in blocks {
        if b.end_min <= now {
            kept.push(b.clone());
        } else if b.start_min >= now {
            redraw.push(b.clone());
        } else {
            kept.push(Draft {
                end_min: now,
                ..b.clone()
            });
            redraw.push(Draft {
                start_min: now,
                ..b.clone()
            });
        }
    }
    (kept, redraw)
}

/// Locked blocks must come through an edit unchanged.
pub fn check_locked_unchanged(locked: &[Draft], submitted: &[Draft]) -> Result<(), String> {
    for l in locked {
        let same = submitted.iter().any(|s| {
            s.id == l.id
                && s.start_min == l.start_min
                && s.end_min == l.end_min
                && s.kind == l.kind
                && s.title == l.title
        });
        if !same {
            return Err(format!(
                "\"{}\" is in the past and cannot change.",
                label(l)
            ));
        }
    }
    Ok(())
}

/// Blocks entirely before `cutoff` are locked. A block crossing it stays editable,
/// but its start may not move earlier than the cutoff (enforced by `validate_edit`).
pub fn is_locked(block: &Draft, cutoff: Option<i64>) -> bool {
    cutoff.is_some_and(|c| block.end_min <= c)
}

/// Editable blocks may not reach back before the cutoff.
pub fn validate_edit(editable: &[Draft], cutoff: Option<i64>) -> Result<(), String> {
    if let Some(c) = cutoff {
        if let Some(b) = editable.iter().find(|b| b.start_min < c) {
            return Err(format!(
                "\"{}\" would start before the re-plan point.",
                label(b)
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b(start: i64, end: i64) -> Draft {
        Draft {
            id: None,
            key: Some(format!("k{start}")),
            kind: BlockKind::Deep,
            title: format!("b{start}"),
            start_min: start,
            end_min: end,
            recurring_id: None,
            event_id: None,
        }
    }

    const W: Window = Window {
        start: 240,
        end: 1680,
    };

    #[test]
    fn validation() {
        assert!(
            validate(&[b(540, 600), b(600, 660)], W).is_ok(),
            "touching is fine"
        );
        assert!(
            validate(&[b(600, 660), b(540, 610)], W).is_err(),
            "overlap, any order"
        );
        assert!(validate(&[b(600, 600)], W).is_err());
        assert!(validate(&[b(200, 300)], W).is_err());
        assert!(validate(&[b(1600, 1690)], W).is_err());
        assert!(
            validate(&[b(1600, 1680)], W).is_ok(),
            "until 04:00 next morning"
        );
    }

    #[test]
    fn commitments_may_overlap_anything_other_kinds_not_each_other() {
        let c = |start, end| Draft {
            kind: BlockKind::Commitment,
            ..b(start, end)
        };
        assert!(validate(&[b(540, 660), c(600, 700)], W).is_ok());
        assert!(validate(&[c(540, 660), c(600, 700)], W).is_ok());
        assert!(
            validate(&[b(540, 660), c(500, 1000), b(600, 700)], W).is_err(),
            "a commitment between them doesn't hide an overlap"
        );
        assert!(validate(&[c(200, 300)], W).is_err(), "still inside the day");
    }

    #[test]
    fn replan_splits_at_now() {
        let blocks = [b(540, 600), b(600, 720), b(780, 840)];
        let (kept, redraw) = replan(&blocks, 650);
        assert_eq!(
            kept,
            vec![
                b(540, 600),
                Draft {
                    end_min: 650,
                    ..b(600, 720)
                }
            ]
        );
        assert_eq!(
            redraw,
            vec![
                Draft {
                    start_min: 650,
                    ..b(600, 720)
                },
                b(780, 840)
            ]
        );
        assert_eq!(kept[1].key, redraw[0].key, "both halves keep the key");
    }

    #[test]
    fn replan_on_a_boundary_does_not_split() {
        let (kept, redraw) = replan(&[b(540, 600), b(600, 660)], 600);
        assert_eq!((kept.len(), redraw.len()), (1, 1));
        let (kept, redraw) = replan(&[], 600);
        assert!(kept.is_empty() && redraw.is_empty());
    }

    #[test]
    fn locking() {
        assert!(is_locked(&b(540, 600), Some(600)));
        assert!(!is_locked(&b(540, 601), Some(600)));
        assert!(!is_locked(&b(540, 600), None));
        let mut moved = b(540, 600);
        moved.id = Some("x".into());
        let mut original = moved.clone();
        assert!(check_locked_unchanged(&[original.clone()], &[moved.clone()]).is_ok());
        moved.title = "renamed".into();
        assert!(check_locked_unchanged(&[original.clone()], &[moved]).is_err());
        original.id = Some("y".into());
        assert!(
            check_locked_unchanged(&[original], &[]).is_err(),
            "cannot delete"
        );
        assert!(validate_edit(&[b(590, 620)], Some(600)).is_err());
        assert!(validate_edit(&[b(600, 620)], Some(600)).is_ok());
    }
}
