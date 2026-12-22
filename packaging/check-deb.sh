#!/bin/sh
# Check a .deb made by packaging/build-deb.sh: the files are at the paths that docs/INSTALL.md
# names, with the right modes, the config files are conffiles, neither the unit nor a
# maintainer script points to /usr/local, and the web token file is made on the device only.
#   packaging/check-deb.sh target/deb/linkwatch_<version>_<arch>.deb
# <version> is the Cargo.toml version (1.0.0-rc.1); the control Version has `~` (1.0.0~rc.1).
# Needs dpkg-deb. Exit 1 names each failed check.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
deb=${1:?path to .deb}
version=$(sh "$root/packaging/deb-version.sh")
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
fail=0
bad() { echo "check-deb: FAIL: $*"; fail=1; }

dpkg-deb -c "$deb" > "$work/list"
dpkg-deb -x "$deb" "$work/root"
dpkg-deb -e "$deb" "$work/control"

# path mode: each file the documents name, with its mode.
while read -r path mode; do
  line=$(grep -E " \./$path\$" "$work/list" || true)
  [ -n "$line" ] || { bad "missing $path"; continue; }
  case "$line" in "$mode "*) ;; *) bad "$path mode: want $mode, have ${line%% *}" ;; esac
done <<'EOF'
usr/bin/linkwatch -rwxr-xr-x
usr/lib/systemd/system/linkwatch.service -rw-r--r--
etc/sysctl.d/90-linkwatch.conf -rw-r--r--
etc/linkwatch/linkwatch.toml -rw-r-----
usr/share/applications/linkwatch.desktop -rw-r--r--
usr/share/doc/linkwatch/README.md -rw-r--r--
usr/share/doc/linkwatch/LICENSE.md -rw-r--r--
EOF

if grep -n '/usr/local' "$work/root/usr/lib/systemd/system/linkwatch.service" "$work"/control/*; then
  bad "the unit or a maintainer script names /usr/local (the package installs under /usr)"
fi
grep -qx 'ExecStart=/usr/bin/linkwatch --config /etc/linkwatch/linkwatch.toml run' \
  "$work/root/usr/lib/systemd/system/linkwatch.service" || bad "ExecStart is not /usr/bin/linkwatch ... run"
doc=$(sed -n 's#^Documentation=file://##p' "$work/root/usr/lib/systemd/system/linkwatch.service")
[ -n "$doc" ] && [ -f "$work/root$doc" ] || bad "Documentation= names a file the package does not install: $doc"

for f in /etc/linkwatch/linkwatch.toml /etc/sysctl.d/90-linkwatch.conf; do
  grep -qx "$f" "$work/control/conffiles" || bad "$f is not a conffile (an upgrade would replace the user's copy)"
done
# The app menu entry (task 0574): its one command opens the UI. No sudo, no code or token in a
# process argument. It needs no package: without xdg-open (no desktop) TryExec hides the entry.
menu=$work/root/usr/share/applications/linkwatch.desktop
if [ -f "$menu" ]; then
  [ "$(grep '^Exec' "$menu")" = 'Exec=xdg-open http://127.0.0.1:8080/' ] \
    || bad "the menu entry does not run exactly: xdg-open http://127.0.0.1:8080/"
  grep -qx 'TryExec=xdg-open' "$menu" || bad "the menu entry has no TryExec=xdg-open"
fi
deps=$(grep -E '^(Pre-Depends|Depends|Recommends|Suggests):' "$work/control/control" || true)
[ "$deps" = 'Depends: adduser | passwd' ] || bad "the package dependencies changed: $deps"

for f in preinst postinst prerm postrm; do
  [ -x "$work/control/$f" ] || bad "maintainer script $f is missing or not executable"
done
grep -qx "Version: $version" "$work/control/control" || bad "control Version is not $version (Cargo.toml)"

# The web token file (task 0440) is made on the device, never shipped: not in the package, not a
# conffile (dpkg would own a secret). The maintainer scripts make, keep and purge it: table test.
if grep -q 'web-credentials' "$work/list" "$work/control/conffiles"; then
  bad "the web token file is in the package or a conffile"
fi
grep -q 'web token --new --yes --quiet' "$work/control/postinst" || bad "postinst does not make the token file with the binary"
sh "$root/packaging/deb/maintainer.test.sh" "$work/control" "$work/root/usr/lib/systemd/system/linkwatch.service" || bad "maintainer script table test (packaging/deb/maintainer.test.sh)"
# deploy/install.sh (no package) makes the same user: its table test runs here.
sh "$root/packaging/install-script.test.sh" || bad "table test of deploy/install.sh (packaging/install-script.test.sh)"

[ "$fail" = 0 ] && echo "check-deb: OK $deb"
exit "$fail"
