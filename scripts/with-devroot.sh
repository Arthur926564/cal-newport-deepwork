#!/usr/bin/env bash
# Run a command with .devroot/ overlaid on /usr inside an unprivileged namespace.
# Does nothing special if the system already provides what is needed.
set -euo pipefail
project="$(cd "$(dirname "$0")/.." && pwd)"
overlay="$project/.devroot/root/usr"

if pkg-config --exists webkit2gtk-4.1 && command -v Xvfb >/dev/null; then
  exec "$@"
fi
if [[ ! -d "$overlay" ]]; then
  if pkg-config --exists webkit2gtk-4.1; then exec "$@"; fi
  echo "webkit2gtk-4.1 is missing: run scripts/devroot-setup.sh or install it" >&2
  exit 1
fi
exec bwrap --dev-bind / / --overlay-src /usr --overlay-src "$overlay" --ro-overlay /usr \
  --die-with-parent -- "$@"
