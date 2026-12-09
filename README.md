# Cloister

**A planner and focus app for Linux, inspired by the book _Deep Work_.** Plan your day in
time blocks, run distraction-free deep sessions, keep score of your deep hours, and end each
day with a shutdown ritual.

No account, no telemetry, no cloud: your data is one SQLite file on your machine.

**[Install](#install)** · [What it does](#what-it-does) ·
[Site blocking](#site-blocking-helper-optional-needs-sudo-once) · [Hyprland](#hyprland)

![A deep session in progress](docs/screenshots/session.png)

## What it does

|                                                                                                                                                                                                                                                          |                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Deep sessions.** Write what you'll produce, where, and your rules, then focus. Pause, end or abandon. A short log records the minutes that count, the quality (1–5), what got done and what distracted you. A crash or sleep never inflates your time. | **Time-block planner.** Plan the day on a vertical timeline (deep, shallow, break, admin, and commitments such as lectures or TA hours) with the mouse or the keyboard. Blocks can repeat weekly: set your term's fixed hours once and each day starts from them. When the day goes off plan, _re-plan from now_: the past is kept, the rest redrawn, and every version stays browsable. A deep block starts a session in one keystroke. |
| ![Planner](docs/screenshots/plan.png)                                                                                                                                                                                                                    | ![Scoreboard](docs/screenshots/scoreboard.png)                                                                                                                                                                                                                                                                                                                                                                                           |
| **Scoreboard (4DX).** One wildly important goal, a weekly deep-hours target, logged hours per day, weeks on target in a row, and a 12-week heatmap. Only logged minutes count.                                                                           | **Shutdown and weekly review.** An editable end-of-day checklist ending with _Shutdown complete_, then a calm screen until morning. Each week, a guided review: hours against target, best and hardest sessions, distraction patterns, next week's target and deep blocks.                                                                                                                                                               |
| ![Weekly review](docs/screenshots/weekly-review.png)                                                                                                                                                                                                     | ![Blocking](docs/screenshots/blocking.png)                                                                                                                                                                                                                                                                                                                                                                                               |
| **Distraction control.** A blocklist of sites and apps, enforced during deep sessions and outside your scheduled internet windows. Crash-safe by design (below).                                                                                         | **Tray, shortcuts and the mini window.** The tray shows the remaining time; start, pause and log an urge without opening the window; a small floating timer follows you across workspaces.                                                                                                                                                                                                                                               |

Notifications are limited to three: a session reaching its planned length, your shutdown
time, and your weekly review.

## Install

Download a package from the [latest release](../../releases/latest) (x86_64):

| Distribution                  | Install                                                  |
| ----------------------------- | -------------------------------------------------------- |
| Debian, Ubuntu, Mint, Pop!_OS | `sudo apt install ./Cloister_*_amd64.deb`                |
| Fedora, openSUSE              | `sudo dnf install ./Cloister-*.x86_64.rpm`               |
| Any other distribution        | `chmod +x Cloister_*_amd64.AppImage`, then run that file |

The .deb and .rpm include the optional site-blocking helper; the AppImage does not (see
[below](#site-blocking-helper-optional-needs-sudo-once)). Cloister is developed on Arch with
Hyprland; GNOME, KDE and other desktops should work but are less tested, so please
[report](../../issues) anything that looks off.

### Arch Linux

An AUR package is planned. Until then, build the package from a clone:

```sh
make devroot     # once, only if webkit2gtk-4.1 is not installed (see Development)
make package     # builds packaging/arch/cloister-*.pkg.tar.zst
sudo pacman -U packaging/arch/cloister-*.pkg.tar.zst
```

### From source

```sh
npm ci
npx tauri build --no-bundle                # target/release/cloister
cargo build --release -p cloister-blockd   # target/release/cloister-blockd (optional)
```

(`make build` makes the separate development build instead; see Development.)

## Site blocking helper (optional, needs sudo once)

Blocking apps needs no privileges: matching processes of your user get SIGTERM. Blocking
sites means writing `/etc/hosts`, which only root can do. So a tiny helper,
`cloister-blockd`, owns its own marked section of that file and keeps it only while the app
renews a 90-second **lease**:

- the session ends, or an internet window opens → the app lifts the block at once;
- the app crashes or is killed → the lease runs out and the helper lifts it within 90 s;
- the helper stops, restarts or the machine reboots → it clears the section when starting
  and when stopping.

With the Arch, .deb or .rpm package: `sudo systemctl enable --now cloister-blockd@$(id -u).service`.
With the AppImage or from source, use the `cloister-blockd_*.tar.gz` from the release (or
build it) and follow [packaging/README-blockd.md](packaging/README-blockd.md). The research behind
this choice (hosts vs firewall vs proxy vs browser extension) is in
[docs/blocking-research.md](docs/blocking-research.md).

## Hyprland

Tauri's global shortcuts use X11 key grabs, which Wayland compositors don't route to the app.
Bind the app's command-line actions instead: a second launch hands them to the running app
and exits. Wayland also doesn't let an app keep itself on top or on every workspace, so the
mini window needs a window rule. For Hyprland 0.53+ with a Lua config (`hyprland.lua`),
checked with `Hyprland --verify-config`:

```lua
hl.exec_cmd("cloister")

hl.bind(mainMod .. "+CTRL+S", hl.dsp.exec_cmd("cloister --toggle"))      -- start / pause
hl.bind(mainMod .. "+CTRL+D", hl.dsp.exec_cmd("cloister --distraction")) -- tally an urge
hl.bind(mainMod .. "+CTRL+M", hl.dsp.exec_cmd("cloister --mini"))        -- mini window
hl.bind(mainMod .. "+CTRL+O", hl.dsp.exec_cmd("cloister --show"))

-- The mini window: floating, on every workspace, top right, never steals focus.
hl.window_rule({
    name  = "cloister-mini",
    match = { title = "^Cloister mini$" },
    float            = true,
    pin              = true,
    size             = "320 48",
    move             = "monitor_w-340 50",
    no_initial_focus = true,
    border_size      = 0,
    no_shadow        = true,
})
```

With an older `hyprland.conf`, the binds are `bind = SUPER CTRL, M, exec, cloister --mini`
and the rule is `windowrulev2 = float, title:^(Cloister mini)$` (plus `pin`, `size 320 48`,
`move 100%-340 50`, `noinitialfocus`). On X11 desktops the shortcuts work out of the box
(configurable in Settings), and the mini window stays on top without any rule.

## Mini window

![Mini window](docs/screenshots/mini.png)

During a session, a small window with your intention and the **minutes** left (no ticking
seconds) appears whenever the main window isn't in front, and goes away when you come back
or the session ends. It's one thin line that slowly fills with "water" as the session goes;
hover it for the Pause, _Urge_ and open buttons. It never takes keyboard focus. Toggle it with `M`, the tray, or `cloister --mini`; turn the
automatic behaviour off in Settings.

## Keyboard

Press `?` in the app for the full list. The essentials: `1`–`7` (or `Alt+1`–`7` while
typing) switch screens. `Ctrl+Enter` starts a session. During a session, `Space` pauses,
`D` logs an urge, `M` shows the mini window and `E` ends it. In the planner, `N` adds a block, `J`/`K` move between
blocks, `Shift+↑↓` moves one, `T` changes its kind, `S` starts it and `R` re-plans from now.

## Your data

Everything lives in one SQLite file (path shown in Settings). **Settings → Your data**
exports all of it to JSON (every table and row, lossless, re-importable) or to one CSV file
per table. Importing replaces everything after saving a backup of the current database.
The schema is ready for sync (UUID keys, `created_at` / `updated_at` / `deleted_at` on every
row, soft deletes), but nothing ever leaves your machine.

## Development

```sh
make devroot   # once: WebKitGTK 4.1 + Xvfb into .devroot/ without root (DECISIONS.md D7)
make check     # prettier, eslint, tsc, rustfmt, clippy, cargo test, vitest, bindings drift
make build     # release binaries
make e2e       # drives the real app headless (Xvfb, private D-Bus, WebDriver)
make dev       # hot-reloading app on your desktop
make screenshots
```

- `crates/core`: all domain logic (sessions, scoring, planner re-plans, week boundaries,
  rituals, blocking policy, export) as tested Rust with no UI dependency. Every write goes
  through one repository layer.
- `crates/blockd`, `crates/blockproto`: the site-blocking helper and its protocol.
- `src-tauri`: the shell (IPC commands, tray, shortcuts, notifications, blocking engine).
- `src`: React views. They call `src/lib/api.ts` only; types are generated from Rust.
- Builds from the repo run as a separate "Cloister (dev)" app with its own data folder, so
  you can keep using the installed app while developing. Only `make package` builds the
  real one. An existing database is backed up before any migration.
- `e2e`: end-to-end tests against the release binary. Blocking runs in dry-run mode there.
  The real helper is exercised on a temporary hosts file, including a SIGKILL of the app.

Design decisions and open questions: [DECISIONS.md](DECISIONS.md). Plan: [PLAN.md](PLAN.md).

## How this was built

Cloister is a personal project that I use every day. It was built with a lot of help from
AI coding tools, and it is tested in depth: over a hundred Rust and TypeScript tests, plus an
end-to-end suite that drives the real app. It is still young software, so export your data
now and then (Settings → Your data), and please report what breaks.

Cloister is an independent project, not affiliated with or endorsed by Cal Newport or the
publishers of _Deep Work_.

## License

[GPL-3.0-or-later](LICENSE). You may use, study, change and share it; anything you
distribute that is built from it must stay under the same license.
