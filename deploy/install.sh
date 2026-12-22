#!/bin/sh
# Install linkwatch as a systemd service. Run as root: sudo ./install.sh [path/to/linkwatch]
# What it does (nothing else):
#   1. copies the binary to /usr/local/bin/linkwatch
#   2. creates system user "linkwatch" (no login, no home)
#   3. installs /etc/linkwatch/linkwatch.toml if missing (never overwrites): deploy/linkwatch.toml,
#      else packaging/linkwatch.toml (a checkout), else examples/linkwatch.toml (a release archive)
#   4. makes the web token file /etc/linkwatch/web-credentials.toml if missing (never prints it;
#      show it with: sudo linkwatch web token)
#   5. installs /etc/sysctl.d/90-linkwatch.conf and applies it
#   6. installs and enables linkwatch.service (does not start it; start with: systemctl start linkwatch)
# Undo: sudo ./install.sh --uninstall   (keeps the data, the config and the user)
set -eu
here=$(cd "$(dirname "$0")" && pwd)
if [ "$(id -u)" -ne 0 ]; then echo "run as root (sudo)"; exit 1; fi

if [ "${1:-}" = "--uninstall" ]; then
  systemctl disable --now linkwatch.service 2>/dev/null || true
  rm -f /etc/systemd/system/linkwatch.service /usr/local/bin/linkwatch /etc/sysctl.d/90-linkwatch.conf
  systemctl daemon-reload
  sysctl --system >/dev/null
  echo "removed; config and web token in /etc/linkwatch, data in /var/lib/linkwatch and the user linkwatch kept"
  exit 0
fi

bin=${1:-$here/linkwatch}
[ -x "$bin" ] || { echo "binary not found: $bin"; exit 1; }
install -m 0755 "$bin" /usr/local/bin/linkwatch
# --user-group: the token file belongs to root:linkwatch, so the group must exist.
# useradd refuses --user-group when the group exists already.
group=--user-group
if getent group linkwatch >/dev/null; then group="--gid linkwatch"; fi
id linkwatch >/dev/null 2>&1 || useradd --system $group --no-create-home --shell /usr/sbin/nologin linkwatch
install -d -m 0755 /etc/linkwatch
if [ ! -f /etc/linkwatch/linkwatch.toml ]; then
  conf=
  for c in "$here/linkwatch.toml" "$here/../packaging/linkwatch.toml" "$here/../examples/linkwatch.toml"; do
    if [ -f "$c" ]; then conf=$c; break; fi
  done
  [ -n "$conf" ] || { echo "no config to install: put one at $here/linkwatch.toml"; exit 1; }
  install -m 0640 -g linkwatch "$conf" /etc/linkwatch/linkwatch.toml
fi
chgrp linkwatch /etc/linkwatch/linkwatch.toml && chmod 0640 /etc/linkwatch/linkwatch.toml
# The web token file (task 0440): made once by the binary (the one writer of its format), never
# printed. Without a listen line the UI then listens on the home network (docs/INSTALL.md).
if [ ! -e /etc/linkwatch/web-credentials.toml ]; then
  /usr/local/bin/linkwatch --config /etc/linkwatch/linkwatch.toml web token --new --yes --quiet >/dev/null 2>&1 \
    || echo "no web token file was made; see: sudo linkwatch web token"
fi
[ -f "$here/site.toml" ] && [ ! -f /etc/linkwatch/site.toml ] && install -m 0644 "$here/site.toml" /etc/linkwatch/site.toml
install -m 0644 "$here/90-linkwatch.conf" /etc/sysctl.d/90-linkwatch.conf
sysctl -p /etc/sysctl.d/90-linkwatch.conf >/dev/null
install -m 0644 "$here/linkwatch.service" /etc/systemd/system/linkwatch.service
systemctl daemon-reload
systemctl enable linkwatch.service
echo "installed. Edit /etc/linkwatch/linkwatch.toml, then: sudo systemctl start linkwatch"
echo "check first: sudo -u linkwatch /usr/local/bin/linkwatch --config /etc/linkwatch/linkwatch.toml check"
echo "web UI token and addresses: sudo linkwatch web token"
