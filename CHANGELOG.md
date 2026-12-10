# Changelog

All notable changes to Cloister. Versions follow [semantic versioning](https://semver.org/);
before 1.0, a minor version may change things in ways you notice.

## Unreleased

- **Import your timetable** from an .ics file (Settings → Timetable): lectures become
  commitments in your plan, a year ahead at most. Update it from a newer file, or remove it,
  from today on; blocks you changed stay as you left them.
- Commitments may now overlap other blocks; overlapping blocks are drawn side by side.
- **Turn on site blocking from the app:** when the helper is installed but off, the Blocking
  page offers a button; your system asks for your password. If it can't (no password dialog
  on the desktop), the page shows the command to run instead.

## 0.1.0

The first public release. Cloister is a planner and focus app for Linux, inspired by the
book _Deep Work_.

- **Deep sessions:** say what you'll produce, where, and your rules, then focus. Pause, end or
  abandon; an honest end-of-session log (minutes that count, quality, what got done, what
  distracted you). A crash or sleep never inflates your time.
- **Time-block planner:** plan the day on a timeline with the mouse or keyboard; deep,
  shallow, break, admin and commitment blocks; weekly repeating blocks; _re-plan from now_
  keeps every version of the day.
- **Scoreboard:** one goal, a weekly deep-hours target, weeks on target in a row, a 12-week
  heatmap.
- **Shutdown ritual and weekly review:** an end-of-day checklist and a calm screen until
  morning; a guided weekly review.
- **Distraction control:** block sites and apps during sessions and outside your internet
  windows. Site blocking uses a small optional helper (`cloister-blockd`) that lifts the
  block by itself if the app crashes.
- **Tray, mini window and command-line actions** (`cloister --toggle`, `--distraction`,
  `--mini`, `--show`) for Wayland compositors such as Hyprland.
- **Your data:** one local SQLite file; export everything to JSON or CSV, import with an
  automatic backup. No account, no telemetry.
- **Packages:** .deb, .rpm and AppImage on the Releases page; an Arch package from the
  repository. The .deb and .rpm include the site-blocking helper.

Before this release the app was called "Deep Work". If you used that version: your data
carries over as is, exports from it still import, and the new helper clears any block the
old one left behind. Replace `deepwork` with `cloister` in your shortcuts, and the mini
window's title is now "Cloister mini".
