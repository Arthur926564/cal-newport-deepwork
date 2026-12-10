# Cloister

**A notebook for deep work.** Plan your day in time blocks, work for long stretches without
interruptions, write down how it went, and end the day with a shutdown ritual.

Cloister brings the practices from Cal Newport's book _Deep Work_ together in one quiet Linux
app. It is not a Pomodoro timer: a session lasts as long as the work needs, nothing tells you
to take a break, and the timer shows minutes, not ticking seconds. What it keeps is an honest
record of how you actually work: what you set out to produce, how long you really focused,
how good that focus was, and what pulled you away. Site and app blocking and the shutdown
ritual make the habit easier to keep.

No account, no telemetry, no cloud: your notebook is one SQLite file on your computer.

**[Install](#install)** · [How it follows the book](docs/guide.md) ·
[Desktops](#desktops) · [Site blocking](#site-blocking)

![The day's plan while a deep session runs](docs/screenshots/plan-in-session.png)

## A day with Cloister

|                                                                                                                                                                                                                                                                                                                   |                                                                                                                                                                                                                                                                             |
| ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Plan the day.** Lay it out in blocks on a timeline: deep, shallow, break, admin, and commitments such as lectures or meetings, which can repeat weekly or come from your timetable's .ics file. When the day goes off plan, _re-plan from now_: the past stays, the rest is redrawn, and every version is kept. | **Work deeply.** Say what you'll produce, where, and by what rules, then start, or press one key on a deep block. Blocking turns on. The tray and a small floating window show the minutes left; when you feel the urge to check something, press `D` and count it instead. |
| ![Planner](docs/screenshots/plan.png)                                                                                                                                                                                                                                                                             | ![A deep session](docs/screenshots/session.png)                                                                                                                                                                                                                             |
| **Write down how it went.** Each session ends with a short log: the minutes that count, focus quality from 1 to 5, what got done, what distracted you. A crash or a sleeping laptop never adds time you didn't work.                                                                                              | **Shut down.** An end-of-day checklist you can edit, ending with _Shutdown complete_. Then a calm screen until the next morning.                                                                                                                                            |
| ![The end-of-session log](docs/screenshots/log.png)                                                                                                                                                                                                                                                               | ![The shutdown ritual](docs/screenshots/shutdown.png)                                                                                                                                                                                                                       |
| **Review the week.** Six short steps: hours against your target, best and hardest sessions, when distractions came, a reflection, next week's target and its deep blocks.                                                                                                                                         | **Keep score.** One goal, a weekly target of deep hours, weeks on target in a row, and a 12-week heatmap. Only logged minutes count.                                                                                                                                        |
| ![Weekly review](docs/screenshots/weekly-review.png)                                                                                                                                                                                                                                                              | ![Scoreboard](docs/screenshots/scoreboard.png)                                                                                                                                                                                                                              |

Notifications are limited to three: a session reaching its planned length, your shutdown
time, and your weekly review. New to the method? [The guide](docs/guide.md) maps each practice
in the book to the screen that holds it.

## Install

Download a package from the [latest release](../../releases/latest) (x86_64):

| Distribution                  | Install                                                                                |
| ----------------------------- | -------------------------------------------------------------------------------------- |
| Ubuntu, Debian, Mint, Pop!_OS | Double-click the `.deb`, or `sudo apt install ./Cloister_*_amd64.deb` from its folder  |
| Fedora, openSUSE              | Double-click the `.rpm`, or `sudo dnf install ./Cloister-*.x86_64.rpm` from its folder |
| Arch Linux                    | Build the package from its PKGBUILD, below (AUR package coming)                        |
| Any other distribution        | The AppImage: `chmod +x Cloister_*_amd64.AppImage`, then run it                        |

On Arch, the PKGBUILD downloads the release's `.deb` and repackages it, helper included:

```sh
git clone https://github.com/Arthur926564/cloister.git
cd cloister/packaging/aur/cloister-bin && makepkg -si
```

The AppImage needs FUSE 2, which recent Ubuntu releases don't install by default:
`sudo apt install libfuse2t64` (Ubuntu 24.04 and later) or `libfuse2` (22.04).

Cloister doesn't update itself and makes no network requests. To hear about new versions,
use **Watch → Custom → Releases** on this page. To build it yourself, see
[docs/development.md](docs/development.md).

## Site blocking

Blocking apps needs no setup: during a session, programs on your list are closed. Blocking
websites needs a small helper, `cloister-blockd`, because only root can change `/etc/hosts`.
The .deb, .rpm and Arch packages include it. Turn it on once: press **Turn on site blocking**
on the Blocking page and enter an administrator's password, or run

```sh
sudo systemctl enable --now cloister-blockd@$(id -u).service
```

What the helper does, and doesn't:

- It only edits its own marked section of `/etc/hosts`, and only while Cloister keeps asking
  it to: if Cloister crashes or is killed, the block lifts by itself within 90 seconds.
- It clears its section when it stops, when it starts, and when the package is removed.
- It is about 250 lines of Rust, runs under a hardened systemd unit, and talks only to your
  user through a socket only your user can open. Turn it off with
  `sudo systemctl disable --now cloister-blockd@$(id -u).service`.

An already open tab may keep working for up to a minute (browser caches). AppImage users can
install the helper from the release's `cloister-blockd_*.tar.gz`; see
[packaging/README-blockd.md](packaging/README-blockd.md). The design and the alternatives
considered are in [docs/blocking-research.md](docs/blocking-research.md).

## Desktops

Cloister is developed on Arch with Hyprland. On X11 desktops (Xfce, Cinnamon, MATE, i3) the
shortcuts in Settings work as they are and the mini window stays on top. Wayland doesn't let
an app grab global shortcuts or keep a window on top, so there you bind the app's command-line
actions instead; a second launch hands them to the running app:

| Command                  | Does                                                             |
| ------------------------ | ---------------------------------------------------------------- |
| `cloister --toggle`      | Pause or resume the session; with none open, show the start form |
| `cloister --distraction` | Count an urge resisted                                           |
| `cloister --mini`        | Show or hide the mini window                                     |
| `cloister --show`        | Bring the main window forward                                    |

If the window opens blank on an NVIDIA card, start it as
`WEBKIT_DISABLE_DMABUF_RENDERER=1 cloister`.

<details>
<summary><b>GNOME</b> (Ubuntu, Fedora Workstation)</summary>

- **Shortcuts:** Settings → Keyboard → View and Customize Shortcuts → Custom Shortcuts → add one
  per command above.
- **Tray:** GNOME shows tray icons only with the _AppIndicator_ extension. Ubuntu has it on;
  on Fedora install _AppIndicator and KStatusNotifierItem Support_. Without it, closing the
  window hides Cloister while it keeps running: open it again from your app list to bring it
  back.
- **Mini window:** GNOME may place it behind other windows. Turn it off in Settings if it gets
  in the way.

Not yet tested on GNOME: please [report](../../issues) what doesn't work.

</details>

<details>
<summary><b>KDE Plasma</b></summary>

- **Shortcuts:** System Settings → Keyboard → Shortcuts → Add New → Command or Script, one per
  command above.
- **Mini window:** System Settings → Window Management → Window Rules → Add New. Match the
  window title `Cloister mini` exactly, then add _Keep above other windows: Force Yes_,
  _Virtual Desktop: Force All Desktops_, _Accept focus: Force No_.

Not yet tested on KDE: please [report](../../issues) what doesn't work.

</details>

<details>
<summary><b>Hyprland</b></summary>

For Hyprland 0.53+ with a Lua config (`hyprland.lua`), checked with `Hyprland --verify-config`:

```lua
hl.exec_cmd("cloister")

hl.bind(mainMod .. "+CTRL+S", hl.dsp.exec_cmd("cloister --toggle"))      -- start / pause
hl.bind(mainMod .. "+CTRL+D", hl.dsp.exec_cmd("cloister --distraction")) -- count an urge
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
`move 100%-340 50`, `noinitialfocus`).

</details>

<details>
<summary><b>Sway</b></summary>

```
bindsym $mod+Ctrl+s exec cloister --toggle
bindsym $mod+Ctrl+d exec cloister --distraction
bindsym $mod+Ctrl+m exec cloister --mini
bindsym $mod+Ctrl+o exec cloister --show

for_window [title="^Cloister mini$"] floating enable, sticky enable, resize set 320 48
no_focus [title="^Cloister mini$"]
```

Not yet tested on Sway: please [report](../../issues) what doesn't work.

</details>

## Keyboard

Press `?` in the app for the full list. The essentials: `1`–`7` (or `Alt+1`–`7` while
typing) switch screens. `Ctrl+Enter` starts a session. During a session, `Space` pauses,
`D` counts an urge, `M` shows the mini window and `E` ends it. In the planner, `N` adds a
block, `J`/`K` move between blocks, `Shift+↑↓` moves one, `T` changes its kind, `S` starts it
and `R` re-plans from now.

## Your data

Everything lives in one SQLite file (its path is shown in Settings). **Settings → Your data**
exports all of it to JSON (every table and row, lossless, re-importable) or to one CSV file
per table. Importing replaces everything after saving a backup of the current database.
Nothing ever leaves your computer.

## How this was built

Cloister is a personal project that I use every day. It was built with a lot of help from AI
coding tools, and it is tested in depth: over a hundred and fifty Rust and TypeScript tests,
plus an end-to-end suite that drives the real app. It is still young software, so export your
data now and then (Settings → Your data), and please [report](../../issues) what breaks.
Contributions are welcome: [docs/development.md](docs/development.md) explains how to build
and test it.

Cloister is an independent project, not affiliated with or endorsed by Cal Newport or the
publishers of _Deep Work_.

## License

[GPL-3.0-or-later](LICENSE). You may use, study, change and share it; anything you
distribute that is built from it must stay under the same license.
