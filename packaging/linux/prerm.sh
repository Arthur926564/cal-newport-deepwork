#!/bin/sh
# .deb/.rpm: before the package is removed (not upgraded), turn the helper off. Stopping it
# clears its section of /etc/hosts. dpkg passes "remove", rpm passes 0.
case "$1" in
  remove | 0) ;;
  *) exit 0 ;;
esac
if [ -d /run/systemd/system ]; then
  for unit in /etc/systemd/system/multi-user.target.wants/cloister-blockd@*.service; do
    [ -L "$unit" ] || continue
    systemctl disable --now "$(basename "$unit")" || true
  done
  systemctl stop 'cloister-blockd@*.service' || true
fi
exit 0
