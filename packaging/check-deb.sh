#!/bin/sh
# Check a .deb made by packaging/build-deb.sh: the files are at the paths that docs/INSTALL.md
# names, with the right modes, the config files are conffiles, and neither the unit nor a
# maintainer script points to /usr/local.
#   packaging/check-deb.sh target/deb/linkwatch_<version>_<arch>.deb
# Needs dpkg-deb. Exit 1 names each failed check.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
deb=${1:?path to .deb}
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -1)
# Debian order: a pre-release suffix sorts before the release only with `~` (1.0.0~rc.1 < 1.0.0);
# with `-` dpkg reads it as a revision, and the upgrade from the candidate to 1.0.0 is a downgrade.
version=$(printf '%s' "$version" | tr '-' '~')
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
for f in postinst prerm postrm; do
  [ -x "$work/control/$f" ] || bad "maintainer script $f is missing or not executable"
done
grep -qx "Version: $version" "$work/control/control" || bad "control Version is not $version (Cargo.toml)"

[ "$fail" = 0 ] && echo "check-deb: OK $deb"
exit "$fail"
