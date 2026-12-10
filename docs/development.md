# Developing Cloister

Cloister is Tauri 2 (Rust) with a React and TypeScript front end, and SQLite through
`rusqlite`. Design decisions and open questions are in [DECISIONS.md](../DECISIONS.md), the
original plan in [PLAN.md](../PLAN.md).

## Build and test

```sh
make devroot   # once: WebKitGTK 4.1 + Xvfb into .devroot/ without root (DECISIONS.md D7)
make check     # prettier, eslint, tsc, rustfmt, clippy, cargo test, vitest, bindings drift
make build     # release binaries (the development identity, see below)
make e2e       # drives the real app headless (Xvfb, private D-Bus, WebDriver)
make dev       # hot-reloading app on your desktop
make screenshots
```

`make devroot` is only needed when `webkit2gtk-4.1` is not installed system-wide.

## Build from source

```sh
npm ci
npx tauri build --no-bundle                # target/release/cloister
cargo build --release -p cloister-blockd   # target/release/cloister-blockd (optional)
```

On Arch, `make package` builds a package from the working tree
(`packaging/arch/cloister-*.pkg.tar.zst`); `make bundle` builds the .deb, .rpm and AppImage
the release job publishes.

## Layout

- `crates/core`: all domain logic (sessions, scoring, planner re-plans, week boundaries,
  rituals, blocking policy, export) as tested Rust with no UI dependency. Every write goes
  through one repository layer.
- `crates/blockd`, `crates/blockproto`: the site-blocking helper and its protocol.
- `src-tauri`: the shell (IPC commands, tray, shortcuts, notifications, blocking engine).
- `src`: React views. They call `src/lib/api.ts` only; types are generated from Rust.
- `e2e`: end-to-end tests against the release binary. Blocking runs in dry-run mode there.
  The real helper is exercised on a temporary hosts file, including a SIGKILL of the app.

## Development builds are a separate app

Builds from the repo run as "Cloister (dev)" with their own data folder and single-instance
lock, and blocking in dry-run mode, so you can keep using the installed app while
developing. Only `make package` and `make bundle` build the real one. An existing database
is backed up before any migration.

## Site blocking design

The research behind the helper (hosts file vs firewall vs proxy vs browser extension) is in
[blocking-research.md](blocking-research.md); installing the helper by hand is in
[packaging/README-blockd.md](../packaging/README-blockd.md).
