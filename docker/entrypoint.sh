#!/usr/bin/env bash
# Starts yomimi on a virtual screen inside the container.
set -euo pipefail

fail() {
  echo "yomimi: $*" >&2
  exit 1
}

if [[ -n "${YOMIMI_REMOTE_PASSWORD_FILE:-}" ]]; then
  YOMIMI_REMOTE_PASSWORD="$(<"$YOMIMI_REMOTE_PASSWORD_FILE")" \
    || fail "couldn't read YOMIMI_REMOTE_PASSWORD_FILE"
  export YOMIMI_REMOTE_PASSWORD
fi
password="${YOMIMI_REMOTE_PASSWORD:-}"
((${#password} >= 6)) \
  || fail "set YOMIMI_REMOTE_PASSWORD to a password of at least 6 characters. Browsers need it to sign in"

# As root, hand the folders yomimi writes to over to PUID:PGID and go on as that user.
if [[ "$(id -u)" == 0 ]]; then
  uid="${PUID:-1000}" gid="${PGID:-1000}"
  [[ "$uid" != 0 ]] || fail "PUID can't be 0: yomimi doesn't run as root"
  mkdir -p /tmp/.X11-unix
  chmod 1777 /tmp/.X11-unix
  for dir in /config /downloads; do
    [[ "$(stat -c %u:%g "$dir")" == "$uid:$gid" ]] || chown "$uid:$gid" "$dir" \
      || fail "couldn't make $dir writable for $uid:$gid"
  done
  exec setpriv --reuid "$uid" --regid "$gid" --clear-groups "$0" "$@"
fi
[[ -w /config && -w /downloads ]] || fail "user $(id -u) can't write to /config and /downloads"

export DISPLAY=:1
# Left behind when the container was stopped.
rm -f /tmp/.X1-lock /tmp/.X11-unix/X1 /tmp/vnc.sock

screen=(-geometry 1320x840 -depth 24 -AlwaysShared)
if [[ "${YOMIMI_DESKTOP:-0}" == 1 ]]; then
  # VNC only looks at the first 8 characters of a password.
  (umask 077 && vncpasswd -f <<<"$password" >/tmp/vnc-password)
  Xvnc "$DISPLAY" "${screen[@]}" -localhost -rfbport 5901 \
    -SecurityTypes VncAuth -PasswordFile /tmp/vnc-password >/tmp/xvnc.log 2>&1 &
  websockify --web /usr/share/novnc 6080 127.0.0.1:5901 >/tmp/novnc.log 2>&1 &
else
  Xvnc "$DISPLAY" "${screen[@]}" -rfbport -1 -rfbunixpath /tmp/vnc.sock -rfbunixmode 0600 \
    -SecurityTypes None >/tmp/xvnc.log 2>&1 &
fi
for _ in {1..50}; do
  [[ -S /tmp/.X11-unix/X1 ]] && break
  sleep 0.1
done
[[ -S /tmp/.X11-unix/X1 ]] || { cat /tmp/xvnc.log >&2; fail "the virtual screen didn't start"; }

matchbox-window-manager -use_titlebar no >/dev/null 2>&1 &
DBUS_SESSION_BUS_ADDRESS="$(dbus-daemon --session --fork --print-address)"
export DBUS_SESSION_BUS_ADDRESS

exec /opt/yomimi/yomimi "$@"
