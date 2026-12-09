#!/bin/sh
# .deb/.rpm: after removal, forget the helper's unit.
if [ -d /run/systemd/system ]; then
  systemctl daemon-reload || true
fi
exit 0
