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

## D14 — Scoreboard rules (2026-12-05)

- **What counts:** the sum of `logged_minutes`, attributed to the day the session started.
  Unlogged sessions count zero. Abandoned sessions count whatever you logged for them,
  because the log is your honest claim (Q5).
- **Streak = consecutive weeks on target**, not days: the weekly target is the lead measure,
  and a daily streak would punish rest days (Newport's shutdown is part of the method). The
  current week extends the streak once met and never breaks it before it is over.
- **Targets are per week, carried forward.** Changing it writes a row for the current week
  only. The first time a target is set, earlier weeks with logged data are pinned to the
  default (10 h) so a new target cannot rewrite history.
- **Heatmap levels** are relative to an even share of the weekly target over 5 days
  (<25 %, <50 %, <100 %, ≥100 %). Single-hue sequential ramp, table view for accessibility.
- **Goal history:** a new goal ends the previous one (kept, with `ended_on`).

## D15 — Planner: revisions, in-place edits, locking (2026-12-05)

- A day's plan is revisions 1..n (`plan_revisions`) with their blocks (`plan_blocks`). Only
  the latest revision is edited, in place. Moving blocks around in the morning is planning,
  not re-planning.
- **Re-plan from now** creates revision n+1 with `replan_from = now`. Blocks that ended are
  copied and locked; the block in progress is split at now; later blocks are copied to be
  redrawn. Nothing in the new revision may start before `replan_from`. Earlier revisions
  stay browsable, read-only. Re-plan count = revisions − 1, shown per day and per week.
- Blocks carry a stable `key` across revisions; sessions link to it (`plan_block_key`), so
  "in session · 40 min logged" follows a block through re-plans. Both halves of a split
  block share the key.
- Times are minutes from local midnight, from `day_start_hour` to +24 h (e.g. 04:00–28:00).
- Past days are read-only; future days can be planned (needed for shutdown and weekly review).
- Snap: 5 min for the mouse, 15 min for the keyboard.
- **Starting a deep block starts the session at once**, intention = block title, planned
  length = what remains of the block (Q7).

## D16 — Optimistic edits with a serialised save queue (2026-12-05)

The planner updates on screen first and saves in the background. Saves run one at a time,
always sending the latest state, and reloads that arrive mid-save are ignored. The backend
also matches an id-less block by its unique key, so a fast second edit cannot duplicate a
block the first save just created.

## D17 — Shutdown and weekly review (2026-12-05)

- The checklist is editable (add, remove, reorder). Ticks are stored per day, so each
  day starts with a fresh checklist. Default items follow Newport's ritual.
- "Shutdown complete" records the time and is refused while a session is open. Unticked
  steps are allowed: it's your ritual, not a gate.
- The calm screen replaces the whole app until the next day begins (`day_start_hour`,
  04:00 by default). "Reopen the workday" asks once more, then marks the shutdown as
  reopened; the record is kept.
- Reminders: shutdown time (default 17:30) and weekly review (default Friday 15:00), each at
  most once a day and never after it's done. "Sent today" lives in memory, so a restart
  can repeat one at most once. These and the session end are the only notifications.
- The review covers the current week from the review day on, and the previous week before
  it. Completing it snapshots hours and target and sets next week's target (only that
  week onward). Planning blocks for next week writes into the planner.
- Best session: highest quality, then most minutes. Worst ("hardest"): the reverse.

## D18 — Distraction control: hosts helper with a lease, SIGTERM for apps (2026-12-05)

Full research and trade-offs: `docs/blocking-research.md`. Summary:

- **Sites:** `/etc/hosts`, written only by `deepwork-blockd`, a small std-only root daemon
  (crates/blockd). It listens on a `0600` socket owned by your UID, accepts only validated
  host names mapped to `0.0.0.0`/`::`, edits only its own marked section, and **drops the
  block when the lease (90 s) is not renewed**. It also clears at start (boot) and on stop.
  The app renews every 30 s, clears on startup and on exit.
- **Apps:** SIGTERM to processes of your UID whose `comm`/exe name matches, every 2 s while
  blocking. Never PID 1, never itself.
- **When:** during an open session (running, or paused by you; not when "interrupted"), and
  when scheduled internet blocks are on, inside their hours, outside the allowed windows,
  before shutdown.
- **Interfaces:** `SiteBlocker` and `AppStopper` in `src-tauri/src/blocker.rs`, each with a
  dry-run implementation that logs JSON lines. `e2e/run.sh` forces dry-run, so tests never
  touch `/etc/hosts` or real processes. The real daemon is tested unprivileged against a
  temporary hosts file, including SIGKILL of the app: the lease clears the block by itself.
- The distraction tally (hotkey, CLI, in-session `D`) was built in M2.
- Installation is a manual sudo step (`packaging/README-blockd.md`). Until then the app
  says "helper not installed" and blocks apps only. Since D28 the installed app can turn an
  installed helper on itself (the system asks for the password).

## D19 — Export/import and packaging (2026-12-05)

- **JSON export** is generic over `sqlite_master`: every table, every row (soft-deleted ones
  too), with the schema version. New tables are included automatically.
- **Import replaces everything** in one transaction, after a `VACUUM INTO` backup to
  `<data dir>/backups/`. Exports from older schema versions load (missing columns take
  their defaults); newer ones are refused. Merging (last-writer-wins on `updated_at`) is
  what sync will need, but isn't needed yet.
- **CSV:** one file per table, RFC 4180 quoting. Exports go to Downloads, with no file dialog
  (one less plugin). Import uses the webview's file input.
- **Packaging:** a `PKGBUILD` built from the working tree (`make package`), shipping the app,
  the helper, a templated unit `deepwork-blockd@<uid>.service`, a desktop file and icons.
  `makepkg -d` skips the dependency check only because WebKitGTK may come from the dev
  root; the package itself depends on `webkit2gtk-4.1`. Build paths are remapped out of
  the binaries. Other OSes: `npx tauri build` with the default bundles is still possible,
  but blocking is Linux-only for now (no helper elsewhere, `/proc` scanning compiles to a
  no-op).

## D20 — Dev builds are a separate app; migrations back up first (2026-12-05)

So you can use the installed app while it is being developed:

- Everything built from the repo (`make build`, `make dev`, e2e) uses
  `src-tauri/tauri.dev.conf.json`: identifier `local.deepwork.app.dev`, name "Deep Work (dev)".
  That gives it its own data folder (`~/.local/share/local.deepwork.app.dev/`) and its own
  single-instance lock, so it runs next to the installed app instead of handing over to it.
  It shows "dev build" under the wordmark.
- Dev builds default to **dry-run blocking** (logged to `blocker-dry-run.jsonl` in their data
  folder). Otherwise a dev build starting up would clear the real helper's block, which
  belongs to the installed app.
- Only `make package` builds the real identity (`local.deepwork.app`). `make screenshots`
  builds one into `target/prod/` to photograph, isolated like every e2e test.
- **Before migrating an existing database**, `Db::open` writes a `VACUUM INTO` copy to
  `backups/before-migration-<time>-v<from>-to-v<to>.db` next to it (last 10 kept). A database
  from a newer version is refused untouched, with a message pointing at the backups.

## D21 — Design pass: calmer, smoother (2026-12-05)

- Your own words (intention, goal, the calm closing line) are set in IBM Plex Serif light.
  The interface stays in Plex Sans.
- Motion only answers actions: a 160 ms fade on view change; colour and border transitions on
  buttons, fields, nav and plan blocks; a 1 px press. The deep-water transition stays the one
  big moment. Everything is disabled under `prefers-reduced-motion`.
- During a session the sidebar dims to 45 % until hovered. A chip with the remaining time
  appears in it when you are on another screen. A hairline under the timer shows progress.
- Fields get a soft focus ring. Thin scrollbars, the logo mark beside the wordmark.

## D22 — Mini window (2026-12-05)

- A second Tauri window (`mini`, title "Deep Work mini"), created hidden at startup:
  borderless, no taskbar entry, not focusable (clicking its buttons never takes keyboard
  focus), asks for always-on-top and all workspaces. X11, macOS and Windows honour that;
  Wayland compositors need a rule (README has the Hyprland Lua rule, validated with
  `Hyprland --verify-config` on 0.57).
- **When it shows** (`mini::should_show`, unit-tested): during a session, when the main
  window isn't in front (hidden, minimised or unfocused). A manual toggle (`M`, tray,
  `deepwork --mini`, closing it) wins until the session ends. Setting `miniWindow` turns the
  automatic part off.
- **Content:** intention, **minutes left only** (no seconds; refreshed every 15 s), Pause,
  Urge, open. Dim (55 %) until hovered, on a solid deep-water background. (Restyled in D24.)

## D23 — Light, dark or system theme (2026-12-05)

- New setting `theme` (`system` | `light` | `dark`, default `system`), stored like every
  other key, so no migration. It sits at the top of Settings and **applies and saves as
  soon as you pick it**; the main settings form keeps whatever theme is stored when saved.
- `src/lib/theme.ts` sets `data-theme` on `<html>`; index.css has the dark palette under
  `[data-theme="dark"]` and under `prefers-color-scheme: dark` unless `data-theme="light"`
  (the two blocks must stay identical). A `localStorage` copy applies the theme before the
  first paint, so a dark theme never flashes light; the database stays the source of truth.
- **Sessions stay deep water in both themes**, and so does the mini window: that is the
  app's one bold moment (D21). Deep mode now also sets `color-scheme: dark` and a readable
  alert colour.
- Native `<select>`s ignore the palette in WebKitGTK (flat grey in dark), so `.field`
  selects draw their own chevron.

## D24 — Mini window restyle (2026-12-05)

- Minutes are the anchor: a large light figure on the left with "min left" (or "time's up",
  "min over") under it; your intention to its right in the serif, two lines at most.
- The window **fills with water from the bottom** as focus time accrues (`sessionProgress`):
  a surface line you feel rather than read, about a pixel a minute, full at the planned end.
  When paused the water goes stiller and "Paused" shows beside the controls.
- Icon buttons (pause/resume, open) and an "Urge n" tally, round hover targets. Only the
  controls are muted now; the old version dimmed everything to 55 % and looked washed out.
- **Half the height** (2026-12-06, on request): one line, 320 × 48 instead of 280 × 96.
  Minutes, then the intention on one line (full text on hover). The controls appear only
  on hover, taking room from the intention, so at rest the intention gets the full width.
  "Paused" shows at rest. The water keeps rising from the bottom but without a surface
  line, which struck through the text at this height. Your `hyprland.lua` rule must say
  `size = "320 48"` (README updated).
- **Why it stayed 200 px tall on Hyprland:** `.resizable(false)` makes GTK pin a window's
  min and max size to its content's natural size, and WebKit's natural height is 200 px,
  so the window sent `min = max = 320 × 200` and no size, asked by us or by a window rule,
  could shrink it. The window is resizable now (it has no frame to drag anyway). Xvfb has
  no window manager to enforce those limits, so e2e could not see it; checked on Hyprland
  with `WAYLAND_DEBUG=1`.

## D25 — Weekly repeating blocks and commitments (2026-12-06)

- **Commitment**, a fifth block kind, for fixed time (lectures, TA hours, meetings), as in
  Newport's planner where appointments go in first. Drawn hatched. Never deep, never starts
  a session, counted apart in the day's totals, shown in the weekly review's "next week"
  step so deep blocks are placed around it.
- **A rule copies its block into days; it is not a calendar layer.** `recurring_blocks`
  holds the rule (kind, title, times, ISO weekdays, first and last day). Opening a day from
  today on that has no plan yet fills it from the rules (`recurring::fill`, called by
  `planner::load`); from then on the copies are ordinary blocks with
  `plan_blocks.recurring_id`. Re-plans, locking and session links needed no change.
  Rejected: computing occurrences on the fly (needs an exceptions table and special cases
  for re-plans and sessions).
- **Never rewrite the past:** past days are never filled or changed, and a day that was
  never opened stays empty once it is past.
- **Changing a rule** ("Apply to this and following", from a copy): from that day on,
  copies nobody edited follow. Edits on the rule's first day or today change it in place;
  edits on a later day split it (the old rule ends the day before, a new one starts there),
  as calendars do for "this and following". A copy deleted for one day stays deleted. A
  copy already under way today is left alone.
- **Stopping:** "Delete this and later" ends the rule the day before, removing that day's
  copy even if edited (unless it is locked or already over). "Stop" in the day summary
  stops it after today.
- **Collisions:** a rule's block is never squeezed in. On already-planned days it is skipped
  and the days are reported ("Not added on Tue 15 Dec"). When two rules collide on a new
  day, commitments win, then the older rule. (Since D29 commitments may overlap anything,
  so only rules of the other kinds can collide.)
- Migration 0007 rebuilds `plan_blocks` (SQLite can't change a `CHECK`) to allow the new
  kind; a test proves existing blocks, soft-deleted ones included, come through.

## D26 — Renamed to Cloister; GPL-3.0-or-later (2026-12-09)

- **Why rename:** "Deep Work" is the book's title and the repo carried Cal Newport's name,
  which is risky for a public project and impossible to own. Cloister (a quiet enclosed place
  for focused work) was checked on GitHub (no productivity tool of that name), the AUR (free)
  and the web (cloister.com is a hotel; cloister.app is the planned domain). The app is
  described as "a planner and focus app inspired by the book _Deep Work_". Rejected: Carrel
  (several young "calm, local-first" desktop apps already use it).
- **Renamed everywhere** while the author is the only user, so no one else's setup breaks
  later: product and window names, the `cloister` command, `cloister-blockd` with its unit,
  socket and hosts markers, crates, the Arch package (`conflicts`/`replaces` `deepwork`),
  `CLOISTER_*` test variables, export file names and the export format.
- **Kept on purpose:** the identifier `local.deepwork.app` (it is the data folder and the
  single-instance lock) and `deepwork.db`. Changing them needs a migration that copies the
  data folder, planned as a separate step.
- **Compatibility:** imports accept `deepwork-export` files; the helper also strips a hosts
  section between the old `deepwork-blockd` markers, so a block left by the old helper is
  cleared when the new one starts.
- **License:** GPL-3.0-or-later. Anyone may use and change it; distributed changes stay open.

## D27 — Release packages from GitHub Actions (2026-12-09)

- **On a `v*` tag**, `.github/workflows/release.yml` builds on Ubuntu 22.04 (old glibc, so the
  files run on newer distributions): tests, then .deb, .rpm and AppImage through Tauri, plus
  `cloister-blockd_<v>_x86_64.tar.gz` and `SHA256SUMS`. The Release is a **draft**: nothing is
  public until the author presses Publish. The tag must match the version in `Cargo.toml`,
  `package.json` and a `CHANGELOG.md` section, whose text becomes the release notes.
- **The .deb and .rpm include the helper** and its unit (`src-tauri/tauri.bundle.conf.json`,
  kept apart so `make build` is unchanged). Install never enables it; upgrade restarts a
  running helper; removal disables and stops it, which clears its hosts section
  (`packaging/linux/*.sh`). The AppImage can't install a system service: AppImage users get
  the helper as a tarball with instructions.
- **Not yet:** AppImage auto-update (needs signing keys), the AUR package, Flatpak (its
  sandbox can't run the helper or stop other apps).
- **Release notes (2026-12-10):** GitHub shows every line break, so
  `scripts/release-notes.sh` prints the version's section with wrapped lines joined (lists,
  headings, tables and code blocks kept). The actions moved to their Node 24 majors
  (checkout v7, setup-node v7, upload-artifact v7, action-gh-release v3).

## D29 — Importing a timetable from an .ics file (2026-12-10)

- **Overlap:** commitments may overlap anything; deep, shallow, admin and break blocks still
  can't overlap each other. Overlapping blocks share the width; commitment time is counted
  once. A block stops only at blocks it can't overlap when moved or resized.
- **Storage:** one `calendar_events` row per occurrence, local wall time "YYYY-MM-DDTHH:MM";
  the plan day is computed when a day is filled, with the day-start hour of that moment.
  Copies carry `plan_blocks.event_id`; a re-plan keeps it; they can't become weekly rules.
- **Reading:** `icalendar` parses, `rrule` expands RRULE only; EXDATE, RDATE, overrides,
  cancellations and UNTIL (inclusive) are applied by us. Unknown zones (Windows names) are
  read as local time with a warning. A year ahead at most; 5,000 occurrences at most.
- **Updates** match occurrences one to one: (UID, occurrence), then (UID, plan day), then
  (title, plan day); ambiguous matches don't pair. Planned days change from today on, like
  weekly rules: never the past, started blocks, re-planned time, or copies you changed or
  deleted. Preview and import use the same diff. No network: you import a file.
## D28 — Turning the site-blocking helper on from the app (2026-12-10)

- **States:** the helper not answering is `Off` when its unit file is installed (in any of
  systemd's unit folders) and `NotInstalled` otherwise. `PermissionDenied` on the socket is
  `OtherUser`: the helper serves one account per machine (one socket, one hosts section), and
  a second account turning it on would take it from the first, so the button is hidden then.
  So is a silent helper enabled for another uid (a `cloister-blockd@<uid>` link in a `*.wants`
  folder of `/etc` or `/run`): it may only be restarting. The folders are read only when the
  helper is silent (the page polls every 1.5 s). On click, the command checks the state
  again and asks `systemctl list-units --all 'cloister-blockd@*'` (no password) for an
  instance of another uid, started without being enabled; either refuses.
- **The button** runs `systemctl --no-reload enable --now cloister-blockd@<uid>.service`
  (argument list, uid from `getuid`, stdin closed so a terminal never becomes the prompt, no
  `--no-ask-password`). polkit asks through the desktop's dialog, once per action (enable,
  start), so one or two prompts; `--no-reload` spares a third (the packages already
  reloaded). One run at a time, across page visits. Not pkexec: its prompt reads "run
  systemctl as the super user". Not a shipped polkit rule: it would widen what any process
  running as the user can do.
- **Failures** carry a kind that picks the hint. `auth`: no password (cancelled, or no
  polkit agent on bare Hyprland or Sway, where it fails at once); the page shows the
  command with a Copy button, and says the helper starts at boot if only the start's
  prompt was cancelled. `start`: the helper didn't start; the page shows its log command.
  `conflict` and `busy`: the reason only, since the command would do what was refused.
- **Only the installed app may:** refused in dev builds and whenever `CLOISTER_BLOCKER` or
  `CLOISTER_BLOCKD_SOCKET` is set, and `Off` is only reported there (or with the test-only
  `CLOISTER_BLOCKD_UNIT_DIR`), so tests never show a working button. The real click is
  checked by hand after `make package`.
- **No Turn off button:** the helper does nothing unless the app renews a lease, turning it
  off needs the password again, and removing the package turns it off.

## Open questions for me

- **Q1 (settled: installed with the package).** Please run
  `sudo pacman -S --needed webkit2gtk-4.1` when convenient (see D7).
- **Q2.** When a session is interrupted (crash/sleep), I pause it and let you resume or end it.
  Alternative: end it automatically at the last heartbeat. Tell me if you prefer that.
- **Q3.** Default session length is 90 min, and presets are 25/50/90/120. Change it in Settings.
- **Q4.** Distraction log: the hotkey only tallies (no note), to stay one keystroke. Notes go
  in the end-of-session log. A note prompt would cost a context switch.
- **Q5.** Should abandoned sessions count towards the score at all? I count their logged
  minutes, which you can set to 0. Excluding them outright is a one-line change.
- **Q6.** Default weekly target is 10 h until you set one.
- **Q7.** `S` on a deep block starts the session straight away, without location or rules.
  Alternative: open the start form pre-filled. One keystroke seemed closer to the method.
- **Q8.** Editing today's first revision after the day has begun is not counted as a re-plan.
  Only "Re-plan from now" is. Locking all past time from the first revision is possible.
- **Q9.** The calm state lifts when the day starts (04:00 by default), not at a separate
  "morning" hour. Say if you want a distinct wake-up time.
- **Q10.** Defaults: shutdown reminder 17:30, weekly review Friday 15:00. Change them in
  Settings; leave a time empty to turn a reminder off.
- **Q11.** Blocking stays on while a session is paused (a pause is not a break from the
  rules). Say if a pause should lift it.
- **Q12.** Blocked apps are closed (SIGTERM), not hidden. Hiding via `hyprctl` is possible
  but Hyprland-only, and hidden apps still notify.
- **Q13 (settled: the helper runs on your machine).** Install the helper when you're ready
  (needs sudo, see packaging/README-blockd.md). I didn't install it: it needs root and
  modifies /etc/hosts.
- **Q14 (settled: GPL-3.0-or-later, D26).** The package licence is set to "unspecified":
  pick one (MIT, GPL…) if you publish it.
- **Q15.** Should the mini window (and sessions) follow the light theme instead of always
  going deep water? I kept deep water as the session signature (D23); it is a CSS change.
- **Q16.** Repeats are weekly on chosen weekdays, for N weeks or with no end (D25). Every
  other week, or skipping a reading week in one go, would come next if you need them;
  deleting one copy covers a single skipped week today.
- **Q17.** One "Commitment" kind for lectures and TA work alike; the title tells them apart.
  Say if you want them separated (for example in the weekly review).
- **Q18.** Importing a timetable from an `.ics` file (your course schedule) is not built.
  It would create rules like the ones above.
