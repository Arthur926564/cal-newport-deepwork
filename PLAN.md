# PLAN

Status: `[ ]` todo · `[x]` done (tests + lint + typecheck + build + run-verified, committed).

## Definition of done (every milestone)

1. `make check` green (prettier, eslint, tsc, vitest, rustfmt, clippy `-D warnings`, cargo test).
2. `make build` produces the app binary.
3. The feature is exercised in the real app (headless Xvfb + WebDriver, `make e2e`).
4. Committed on `feat/deep-work`; ticked here with a short note.

## M1 — Scaffold `[x]`

Built: core crate (migrations, `entity!` repository, settings, day/week time logic), Tauri
shell, React shell with digit-key navigation, e2e harness (Xvfb + WebDriver) proving a
setting survives restart.

Tasks

- Cargo workspace: `crates/core` (domain, storage, services; no Tauri) + `src-tauri` (shell).
- React + TS + Vite + Tailwind frontend; typed IPC (Rust types exported to TS).
- SQLite with versioned migrations; generic repository (UUID, created/updated/deleted_at).
- Settings entity end-to-end as the proof of the stack.
- `make check`, `make build`, `make e2e`; unprivileged WebKitGTK dev root.

Acceptance

- App launches, creates the DB in the data dir, shows the shell with keyboard navigation.
- A setting changed in the UI survives a restart.
- Migrations are tested (fresh DB, re-open is a no-op); every table has the sync columns (tested).

## M2 — Deep sessions `[x]`

Built: session state machine in core (pauses as rows, heartbeat + crash recovery,
one-open-session unique index, honest log limits), tray with live remaining time and
controls, X11 global shortcuts + `--toggle/--distraction/--show` CLI for Wayland,
end-of-session notification, immersive "deep water" running view. e2e verifies tray label
via a fake SNI host and fires the real X11 shortcut via XTEST.

Tasks

- Session entity: intention, location, rules, planned minutes; state machine
  running ⇄ paused → completed | abandoned. Pauses stored as rows.
- End-of-session log: actual minutes, quality 1–5, accomplished, distractions.
- Recovery: a session left open by a crash is surfaced, never silently counted.
- Tray: remaining time, start/pause/stop. Session-end notification.
- Global hotkeys: start, log distraction, open app. CLI equivalents for Wayland.

Acceptance

- Start → pause → resume → end → log works; paused time is not counted.
- Abandoned sessions are stored with their real focused time and flagged.
- Only one session can be open at a time (enforced by the DB).
- Tray shows remaining time and can start/stop.

## M3 — Scoreboard `[x]`

Built: goals (with history) and per-week targets, pure scoring module (week totals,
carry-forward targets, week streak, heat levels), scoreboard screen with goal hero,
week bars vs target, stats and 12-week heatmap with tooltips and table view. e2e seeds 12
weeks of data and verifies totals, streak stability when the target changes, and the heatmap.

Tasks

- One wildly important goal (history kept) + weekly deep-hours target (per-week snapshot).
- Pure functions: day attribution, week boundaries (configurable first day), totals, streak, heatmap.
- UI: today, week vs target, per-day bars, streak, 12-week heatmap.

Acceptance

- Only logged deep minutes count. DST and week-boundary cases unit-tested.
- Changing the target does not rewrite past weeks.

## M4 — Time-block planner `[x]`

Built: revisions and blocks with stable keys, pure re-plan rules (lock past, split at now,
no reaching back), vertical timeline with mouse create/move/resize and full keyboard
control, revision browser, re-plan counts per day/week, start session from a deep block.
e2e drives real mouse drags, re-plans at a fixed clock, browses history, starts a session.

Tasks

- Day plan with immutable revisions; blocks deep/shallow/break/admin.
- Vertical timeline: create, move, resize, edit by mouse and keyboard.
- "Re-plan from now": past blocks locked, straddling block split, remainder redrawn.
- Start a deep block → session pre-filled with its intention, linked to the block.

Acceptance

- Re-plan rules are pure and tested; every revision is retained and browsable.
- Re-plan count visible for the day and week.

## M5 — Shutdown ritual + weekly review `[x]`

Built: editable shutdown checklist with daily ticks, tomorrow's plan preview, "Shutdown
complete" with a calm full-screen state until the next day and an explicit way out;
shutdown and review reminders; six-step weekly review (hours, best/worst, distraction
patterns, reflection, next target, next week's deep blocks) with history. e2e uses a fake
notification daemon to check reminders fire once and never after shutdown.

Tasks

- Editable checklist; per-day ticks; "Shutdown complete" records time.
- Calm "done" state until morning (configurable day-start hour), with an explicit way out.
- Scheduled shutdown-time and weekly-review notifications.
- Guided weekly review: hours vs target, best/worst sessions, distraction patterns,
  next target, plan next week's deep blocks.

Acceptance

- Shutdown state survives restart and lifts next morning (tested with injected clock).
- Review day configurable; completed reviews browsable.

## M6 — Distraction control `[x]`

Built: research doc, `deepwork-blockd` (hosts helper with lease, strict validation,
clear on start/stop, systemd unit with hardening), shared protocol crate, pure blocking
policy (sessions and scheduled internet blocks), blocklist editor and live status, app
stopping by process name, dry-run implementations. e2e: dry-run flow through the UI, and the
real helper against a temp hosts file surviving a SIGKILL of the app.

Tasks

- `docs/blocking-research.md`; choice recorded in DECISIONS.md.
- `Blocker` trait: dry-run + real Linux implementation. Privileged install = manual command.
- Blocklists (sites, apps); active during deep sessions; scheduled "internet" windows.
- Crash safety: lease/heartbeat so blocks expire without the app; cleanup on startup.
- Distraction tally via hotkey during a session.

Acceptance

- Policy (what is blocked when) is pure and tested.
- Killing the app with SIGKILL during a session leaves nothing blocked after restart / lease expiry.
- No system file is modified by dev or tests.

## M7 — Export/import, settings, polish, packaging `[x]`

Built: lossless JSON export/import (with backup) and CSV export, "Your data" in Settings,
keyboard help (`?`), Arch package (`make package`, verified by running e2e against the
packaged binary), templated helper unit, desktop file, README with screenshots generated
from demo data (`make screenshots`).

Tasks

- JSON export/import (lossless, round-trip tested), CSV export per table.
- Settings screen; keyboard help; visual polish; empty states.
- Arch package (PKGBUILD) + release binary; README with screenshots.

Acceptance

- export → wipe → import → export yields identical data.
- `make package` produces an installable artifact for Arch.
