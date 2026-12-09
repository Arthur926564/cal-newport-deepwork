# Blocking distractions on Linux (Arch, Hyprland): research

Goal: during deep work, and outside scheduled internet windows, make distracting sites and
apps unavailable. Hard requirement: a session ending **or the app crashing** always removes
the block. Constraints: no root for the app itself; any privileged part is installed by
hand, once.

## What is being blocked

| Target | Where the distraction lives                                                          |
| ------ | ------------------------------------------------------------------------------------ |
| Sites  | Firefox and Brave on this machine (both have optional DNS-over-HTTPS); Electron apps |
| Apps   | Native or Electron apps (Discord, Slack, Telegram, Steam), running as your user      |

## Options for sites

### 1. `/etc/hosts` written by a privileged helper

- **How:** map each blocked name to `0.0.0.0` and `::` in a marked section of `/etc/hosts`.
- **Coverage:** every program using the system resolver. Firefox with DoH still honours
  hosts (`network.trr.exclude-etc-hosts` defaults to true). Chromium/Brave's built-in
  resolver parses `/etc/hosts` too. On Arch, `nss-files` runs before DNS and there is no
  nscd by default, so changes apply on the next lookup.
- **Limits:** no wildcards, so `youtube.com` needs `www.youtube.com` and `m.youtube.com`
  listed (expanded automatically). Browsers cache lookups for about a minute, and open
  keep-alive connections survive, so a tab already open may keep working briefly. Anyone
  with root can undo it, which is fine: this is about friction, not security.
- **Privilege:** root is needed to write `/etc/hosts`.
- **Crash safety:** needs something that outlives the app. A small root daemon holding the
  block under a **lease** the app renews: no renewal means the block goes away.

### 2. Firewall (nftables) by IP

- Resolve the names, then drop their IPs. CDNs share IPs (blocking YouTube can break Google)
  and IPs rotate. Doing it properly needs a DNS-aware firewall (dnsmasq + nft sets), which
  is much more machinery for a worse result. **Rejected.**

### 3. Local filtering proxy

- An unprivileged HTTP CONNECT proxy filtering by host, with a PAC file
  `PROXY 127.0.0.1:N; DIRECT` so a dead proxy fails open.
- Each browser must be configured: Firefox has its own setting, and Brave/Chromium on a
  non-GNOME desktop needs a command-line flag or environment. Bypassing it is one setting
  away, and non-browser apps ignore it. **Rejected:** too fragile on Hyprland.

### 4. Companion browser extension

- Can block exact URLs and show a calm "blocked" page. No root, and it fails open naturally:
  the extension polls the app over native messaging and unblocks when the lease is stale.
- Release Firefox only installs **signed** extensions permanently (AMO signing needs an
  account and API keys). Each browser needs its own install, and other apps aren't covered.
- **Kept as a possible later addition** (better UX in the browser), not the primary mechanism.

### 5. Closing or hiding apps

- Sites live in browsers, so this cannot block sites. It is the right tool for **apps**.

## Options for apps

| Approach                                                            | Notes                                                                                                        |
| ------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------ |
| SIGTERM matching processes (`/proc/*/comm`, exe name), own UID only | Unprivileged, works on any desktop, lets apps save state. Crash-safe by nature: it stops when the app stops. |
| Hide windows (Hyprland special workspace via `hyprctl`)             | Hyprland-only, the app keeps running and notifying. Restoring windows after a crash is not guaranteed.       |
| cgroup freeze (`systemd-run --user --scope`)                        | Only for apps launched through it.                                                                           |

**Choice:** SIGTERM to matching processes owned by your user, checked every 2 s while
blocking is on. Never PID 1, never this app, never another user's processes.

## Decision

- **Sites:** `/etc/hosts` via `cloister-blockd`, a small root daemon (about 300 lines,
  std-only Rust) that:
  - listens on a Unix socket only your user can open (`0600`, owned by your UID);
  - accepts `apply(domains, lease ≤ 300 s)`, `clear` and `status`. Names are strictly
    validated and always mapped to `0.0.0.0` / `::`, so it cannot be used to redirect
    traffic;
  - edits only its own `# BEGIN cloister-blockd` … `# END cloister-blockd` section;
  - **clears the section when the lease expires**, at start (boot) and when stopped
    (`ExecStopPost`).
- The app renews the lease every 30 s with a 90 s lease, and clears at startup and when
  blocking ends. If it crashes, the block is gone within 90 s, with no help from the app.
- **Apps:** SIGTERM in-process, as above.
- Both sit behind interfaces with **dry-run** implementations, used by every test. Nothing
  in development or tests touches `/etc/hosts` or kills your processes. The real daemon is
  tested against a temporary hosts file.

## Crash-safety matrix

| Event                               | Site block                                       | App block                      |
| ----------------------------------- | ------------------------------------------------ | ------------------------------ |
| Session ends, internet window opens | app sends `clear` at once                        | scanning stops                 |
| App crashes or is killed            | lease expires, daemon clears (≤ 90 s)            | nothing running to kill        |
| App restarts                        | sends `clear`, re-applies only if policy says so | resumes only if policy says so |
| Daemon crashes                      | systemd restarts it; start clears                | n/a                            |
| Power loss mid-block                | daemon clears at boot                            | n/a                            |
| Daemon stopped or uninstalled       | `ExecStopPost` clears; uninstall steps clear too | n/a                            |

## Installing the helper (manual, once, needs sudo)

See `packaging/README-blockd.md`. Without the helper, the app shows "Site blocking
helper not installed" and blocks apps only.
