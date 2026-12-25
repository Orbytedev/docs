#!/bin/sh
set -eu

: "${SUDO_UID:?run this with sudo}"
HOME=$(getent passwd "$SUDO_UID" | cut -d: -f6)
export HOME

exec unshare --net -- sh -c '
  set -eu
  ip link set lo up
  if ip route get 1.1.1.1 >/dev/null 2>&1; then
    echo "the network is still reachable" >&2
    exit 1
  fi
  exec setpriv --reuid="$SUDO_UID" --regid="$SUDO_GID" --init-groups -- "$@"
' offline "$@"
