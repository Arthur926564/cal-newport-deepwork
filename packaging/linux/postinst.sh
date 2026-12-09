#!/bin/sh
# .deb/.rpm: after install or upgrade, let systemd see the helper's unit and restart any
# helper already running so it uses the new binary. Never enables anything by itself.
if [ -d /run/systemd/system ]; then
  systemctl daemon-reload || true
  systemctl try-restart 'cloister-blockd@*.service' || true
fi
exit 0
