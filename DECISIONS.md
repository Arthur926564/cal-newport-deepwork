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

## Open questions for me

- **Q1.** Please run `sudo pacman -S --needed webkit2gtk-4.1` when convenient (see D7).
