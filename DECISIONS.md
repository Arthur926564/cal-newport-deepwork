# Architecture decision log

## D1 — Domain logic lives in Rust (`crates/core`), React is a view (2026-12-05)

The tray, CLI actions, schedulers and blocking must work with the window hidden, so the
session state machine and policies cannot live in the webview. One implementation, in Rust.
`crates/core` has no Tauri dependency, so domain tests need neither WebKitGTK nor a display.
Vitest covers frontend-only logic (formatting, timeline geometry) and components.

## D2 — SQLite via `rusqlite` (bundled) + `rusqlite_migration` (2026-12-05)

Single-user, synchronous, embedded: an async ORM buys nothing. Migrations are plain SQL files,
append-only, tracked with `PRAGMA user_version`.

## D3 — Sync-ready schema (2026-12-05)

Every table: `id TEXT` (UUIDv7), `created_at`, `updated_at`, `deleted_at` (UTC epoch ms).
All writes go through the generic repository in `crates/core/src/repo`; deletes are soft.
A test walks `sqlite_master` and fails if a table lacks these columns. Nothing syncs.

## D4 — Time model (2026-12-05)

Instants are UTC epoch milliseconds. Anything the user thinks of as "a day" is stored as a
local calendar date (`YYYY-MM-DD`) fixed at write time, so travelling does not rewrite
history. A day begins at a configurable hour (default 04:00).

## D5 — TypeScript 6.0, not 7.0 (2026-12-05)

`typescript-eslint` does not support TS 7 yet (peer range `<6.1.0`).

## D6 — IPC types generated from Rust with `ts-rs` (2026-12-05)

`cargo test` writes `src/bindings/`. The files are committed; `make check` fails on drift.

## D7 — WebKitGTK 4.1 from a project-local dev root (2026-12-05)

`webkit2gtk-4.1` (required by Tauri 2) was not installed and installing needs sudo.
`scripts/devroot-setup.sh` downloads the official Arch packages (plus Xvfb), verifies their
signatures, extracts them to `.devroot/` (gitignored); `scripts/with-devroot.sh` overlays them
on `/usr` inside an unprivileged bubblewrap namespace. The system is not modified.
If the package is installed system-wide the wrapper becomes a no-op.

## D8 — GUI verification under Xvfb + WebDriver (2026-12-05)

Runs never appear on your Hyprland session and use a throwaway data directory
(`DEEPWORK_DATA_DIR`).

## D9 — Cargo MSRV-aware resolver; Tauri held at 2.12 (2026-12-05)

Tauri 2.13 needs rustc 1.92; you have 1.91.1. `resolver = "3"` picks compatible releases
instead of changing your toolchain. The npm `@tauri-apps/*` packages are pinned to match.

## D10 — Global shortcuts: X11 grabs plus a CLI for Wayland (2026-12-05)

`tauri-plugin-global-shortcut` grabs keys through X11. Under Hyprland that only fires while an
XWayland window has focus, so it cannot be relied on. Every shortcut action is also a flag
(`deepwork --toggle | --distraction | --show`). A second launch forwards its flags to the
running app over D-Bus (single-instance plugin) and exits in ~50 ms: bind those in
`hyprland.conf`. The in-app shortcuts stay for X11 desktops, other OSes and XWayland focus.
Defaults: Ctrl+Alt+S / D / O, editable in Settings.

## D11 — Session timing: pauses as rows, heartbeat, honest recovery (2026-12-05)

Focus time = wall time − pauses, computed from stored timestamps, never from a running counter.
The ticker records `last_seen_at` every 15 s. If a running session has not been seen for
over 2 min (crash, quit, suspend), it is paused at the last moment it was seen and flagged
`interrupted`. You decide whether to resume or end. The end-of-session log may claim up
to the full wall span (rounded up), because time spent working away from the computer is
real. The scoreboard counts **only** `logged_minutes`; abandoned sessions can be logged with
their real minutes but are flagged. One open session at a time is enforced by a unique index.

## D12 — Closing the window hides it to the tray (2026-12-05)

The session must keep timing. Quit from the tray menu. If no tray host is running, the close
button quits as normal.

## D13 — Real tray and shortcut checks in e2e (2026-12-05)

`e2e/tray_watcher.py` is a minimal StatusNotifierWatcher on the private test bus: it reads the
tray label and menu the way Waybar does. `e2e/xkey.py` sends real X key events through XTEST
(via ctypes, no new dependency) to exercise the global shortcuts.

## Open questions for me

- **Q1.** Please run `sudo pacman -S --needed webkit2gtk-4.1` when convenient (see D7).
- **Q2.** When a session is interrupted (crash/sleep), I pause it and let you resume or end it.
  Alternative: end it automatically at the last heartbeat. Tell me if you prefer that.
- **Q3.** Default session length is 90 min, and presets are 25/50/90/120. Change it in Settings.
- **Q4.** Distraction log: the hotkey only tallies (no note), to stay one keystroke. Notes go
  in the end-of-session log. A note prompt would cost a context switch.
