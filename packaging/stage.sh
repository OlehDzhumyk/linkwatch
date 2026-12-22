#!/bin/sh
# Put the files of the package below a folder, at their install paths and with their modes.
# build-deb.sh and build-rpm.sh both use it, so the two packages hold the same files.
#   packaging/stage.sh <linkwatch binary> <folder>
# Needs GNU install (-D).
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
bin=${1:?path to linkwatch binary}
stage=${2:?folder to fill}

install -D -m 0755 "$bin" "$stage/usr/bin/linkwatch"
# The service of deploy/install.sh names /usr/local; the package installs under /usr.
sed 's#/usr/local/#/usr/#g' "$root/deploy/linkwatch.service" > "$stage/linkwatch.service"
install -D -m 0644 "$stage/linkwatch.service" "$stage/usr/lib/systemd/system/linkwatch.service"
rm "$stage/linkwatch.service"
install -D -m 0644 "$root/deploy/90-linkwatch.conf" "$stage/etc/sysctl.d/90-linkwatch.conf"
install -D -m 0640 "$root/packaging/linkwatch.toml" "$stage/etc/linkwatch/linkwatch.toml"
# The app menu entry (task 0574). It only opens the URL of the default port: no rights, no secret.
install -D -m 0644 "$root/packaging/linkwatch.desktop" "$stage/usr/share/applications/linkwatch.desktop"
install -D -m 0644 "$root/README.md" "$stage/usr/share/doc/linkwatch/README.md"
install -D -m 0644 "$root/LICENSE.md" "$stage/usr/share/doc/linkwatch/LICENSE.md"
install -D -m 0644 "$root/docs/FEATURES.md" "$stage/usr/share/doc/linkwatch/FEATURES.md"
install -D -m 0644 "$root/examples/linkwatch.toml" "$stage/usr/share/doc/linkwatch/examples/linkwatch.toml"
install -D -m 0644 "$root/examples/site.toml" "$stage/usr/share/doc/linkwatch/examples/site.toml"
