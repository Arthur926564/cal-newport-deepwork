#!/usr/bin/env bash
# Run the end-to-end tests fully isolated from the desktop session:
# own X server, own D-Bus session (no tray/notification leakage), throwaway HOME-like dirs.
set -euo pipefail
cd "$(dirname "$0")/.."

tmp=$(mktemp -d "${TMPDIR:-/tmp}/cloister-e2e.XXXXXX")
Xvfb -displayfd 3 -screen 0 1280x900x24 -nolisten tcp 3>"$tmp/display" 2>"$tmp/xvfb.log" &
xvfb=$!
trap 'kill $xvfb 2>/dev/null || true; wait $xvfb 2>/dev/null || true; rm -rf "$tmp"' EXIT
for _ in $(seq 100); do [[ -s "$tmp/display" ]] && break; sleep 0.1; done
[[ -s "$tmp/display" ]] || { cat "$tmp/xvfb.log" >&2; exit 1; }

mkdir -p "$tmp"/{runtime,data,config,cache}
chmod 700 "$tmp/runtime"
files=("$@")
[[ ${#files[@]} -gt 0 ]] || files=(e2e/*.e2e.mjs)

env -u WAYLAND_DISPLAY -u HYPRLAND_INSTANCE_SIGNATURE \
  DISPLAY=":$(cat "$tmp/display")" GDK_BACKEND=x11 XDG_SESSION_TYPE=x11 \
  XDG_RUNTIME_DIR="$tmp/runtime" XDG_DATA_HOME="$tmp/data" \
  XDG_CONFIG_HOME="$tmp/config" XDG_CACHE_HOME="$tmp/cache" \
  WEBKIT_DISABLE_DMABUF_RENDERER=1 E2E_TMP="$tmp" NO_AT_BRIDGE=1 \
  CLOISTER_BLOCKER="dry-run:$tmp/blocker.jsonl" CLOISTER_EXPORT_DIR="$tmp/exports" \
  dbus-run-session --config-file=e2e/dbus.conf -- node --test --test-concurrency=1 --test-reporter=spec "${files[@]}"
