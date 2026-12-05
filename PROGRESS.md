# Progress

## Done

- **M1 Scaffold**: workspace, SQLite + migrations, generic repository, settings end to end,
  `make check` / `build` / `e2e`.
- **M2 Deep sessions**: start/pause/resume/end/abandon, log form, tray timer and menu,
  global shortcuts and CLI actions, crash recovery (D10 to D12).
- **M3 Scoreboard**: one goal, weekly target, week chart, week streak, 12-week heatmap (D14).
- **M4 Planner**: timeline with mouse and keyboard editing, re-plan revisions, sessions from
  blocks (D15, D16).
- **M5 Rituals**: shutdown checklist, calm state, reminders, guided weekly review (D17).
- **M6 Blocking**: sites via a lease-based hosts helper, apps via SIGTERM, scheduled internet
  blocks, all crash-safe and dry-run tested (D18, docs/blocking-research.md).

## Next

- M7 Export/import, settings, polish, packaging, README.

## You need to do

- `sudo pacman -S --needed webkit2gtk-4.1` (until then `make devroot` provides a local copy).
- Hyprland: Tauri's global shortcuts don't fire under Wayland (D10). Add to `hyprland.conf`:
  ```
  bind = CTRL ALT, S, exec, deepwork --toggle
  bind = CTRL ALT, D, exec, deepwork --distraction
  bind = CTRL ALT, O, exec, deepwork --show
  ```
  (use the full path to `target/release/deepwork` until it is installed)
- To block sites, install the helper once (sudo): `packaging/README-blockd.md`.

## Open questions

- Q1 to Q13 under "Open questions for me" in DECISIONS.md.

## Known bugs

- None known.
