# Progress

**Status (2026-12-05): all 7 milestones done**, each committed on `feat/deep-work`.
`make check` is green: 120 Rust tests and 21 Vitest tests, plus clippy, eslint, tsc and
prettier. The 13 end-to-end tests drive the real app headlessly. Nothing was pushed, and
nothing outside the project was modified (`/etc/hosts` untouched).

## Done

- **M1 Scaffold**: Tauri 2 + React + TS + Tailwind, SQLite with versioned migrations, one
  repository layer with sync-ready columns (enforced by a test), `make check/build/e2e`.
- **M2 Deep sessions**: start/pause/resume/end/abandon, end-of-session log, tray timer and
  menu, global shortcuts plus CLI actions for Wayland, crash/sleep recovery (D10 to D12).
- **M3 Scoreboard**: one goal, weekly target per week, week chart, streak of weeks on
  target, 12-week heatmap (D14).
- **M4 Planner**: timeline with mouse and keyboard editing, re-plan from now with full
  revision history, sessions started from deep blocks (D15, D16).
- **M5 Rituals**: shutdown checklist, calm state until morning, shutdown and review
  reminders, six-step weekly review (D17).
- **M6 Blocking**: lease-based `/etc/hosts` helper (`deepwork-blockd`), app stopping,
  scheduled internet blocks, dry-run interfaces. Proven crash-safe against a temp hosts
  file (D18, `docs/blocking-research.md`).
- **M7**: JSON/CSV export, JSON import with backup, keyboard help, Arch package, README
  with screenshots (D19).

## Since then

- **Dev builds are a separate app** (D20): repo builds use their own data folder and instance,
  with dry-run blocking. Your installed app and its data are never touched by development.
- **Automatic backup before migrations** (D20), in `backups/` next to your database.
- **Design pass** (D21): serif for your own words, transitions, a dimmed sidebar plus a
  remaining-time chip during sessions, a progress hairline under the timer.
- **Mini window** (D22): a small floating timer (intention, minutes left, Pause, Urge, open)
  shown during sessions whenever the main window isn't in front. `M`, tray, `deepwork --mini`.
- **Settings page fixed**: it rendered below an empty full-height view, so it looked blank.
  The e2e test now checks the heading is on screen, not just in the page.
- **Light, dark or system theme** (D23) under Settings → Appearance; applies instantly.
- **Mini window restyle** (D24): big minutes, intention in serif, the window fills with water
  as the session goes.
- **Mini window half as tall** (D24): one 320 × 48 line, controls on hover. Update the
  `size` in your Hyprland rule to `"320 48"` (and `move` to `"monitor_w-340 50"`).
- **Repeating blocks and commitments** (D25): "Repeat weekly…" on any block (e.g. TA CS-200,
  Tuesdays 14:15–16:00, 14 weeks). Days fill in when you open them; editing a copy and
  choosing "Apply to this and following" updates the rest; the past never changes. A new
  hatched "Commitment" kind for lectures and TA hours, also shown in the weekly review.

- **Renamed to Cloister, licensed GPL-3.0-or-later** (D26). Your data stays where it is
  (`~/.local/share/local.deepwork.app`). To switch your installed app over:
  1. `sudo systemctl disable --now deepwork-blockd@$(id -u).service` (before upgrading).
  2. `make package && sudo pacman -U packaging/arch/cloister-0.1.0-1-x86_64.pkg.tar.zst`
     (it replaces the `deepwork` package).
  3. `sudo systemctl enable --now cloister-blockd@$(id -u).service`
  4. In `hyprland.lua`: `deepwork` → `cloister` in the binds and exec, and the window rule
     title `^Deep Work mini$` → `^Cloister mini$`.

- **Release job** (D27): pushing a `v*` tag builds .deb, .rpm and AppImage (the first two
  with the site-blocking helper) into a draft GitHub Release. `make bundle` builds the same
  files locally; all three were built and inspected, not yet run on Debian or Fedora. The
  workflow itself has only run locally in pieces: its first real run is the first tag.

## You need to do (5 minutes)

1. `sudo pacman -S --needed webkit2gtk-4.1` (until then, `make devroot` provides a local copy
   for building and testing).
2. `make package && sudo pacman -U packaging/arch/cloister-0.1.0-1-x86_64.pkg.tar.zst`
3. To block sites: `sudo systemctl enable --now cloister-blockd@$(id -u).service`
4. In `~/.config/hypr/hyprland.lua`: the binds and the mini-window rule from the README's
   "Hyprland" section (Lua syntax for your 0.57, validated with `Hyprland --verify-config`).
5. Run it on your real session once and tell me what looks off. I only ever ran the GUI
   headless (Xvfb, X11 backend), never on your Hyprland/Wayland desktop.

## Open questions

Q1 to Q14 under "Open questions for me" in DECISIONS.md. The ones most worth a look: Q2
(interrupted sessions pause rather than end), Q5 (do abandoned sessions count), Q7 (`S`
starts a block's session immediately), Q11 (blocking stays on while paused).

## Known limitations

- Global shortcuts don't fire on Wayland (Tauri uses X11 grabs): use the CLI bindings above.
- The mini window's "show when the main window isn't in front" relies on focus events; it
  was tested headless (X11), not yet on your Hyprland session.
- Waybar shows the tray icon and tooltip but may not show the tray _label_. The remaining
  time is in the tooltip and as the first menu row in every case.
- Site blocking acts on new connections: an already-open tab can keep working for up to a
  minute (browser DNS cache, keep-alive connections).
- Reminders remember what they sent in memory: restarting after your shutdown time can
  repeat the shutdown reminder once.
- Tauri is held at 2.12 because rustc is 1.91.1 (`rustup update` would allow 2.13; D9).
- Not verified on this machine: the helper running as root under systemd (its code and
  hardening are tested unprivileged, the unit itself is not), and the real tray in Waybar.

## Next ideas (not started)

- Companion browser extension for a friendlier "blocked" page (research doc, option 4).
- Merge import (last-writer-wins) as the first step towards sync.
