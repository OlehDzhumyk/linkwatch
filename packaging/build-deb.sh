#!/bin/sh
# Build a .deb from a compiled binary. Needs only dpkg-deb (Debian/Ubuntu/Raspberry Pi OS).
#   packaging/build-deb.sh target/release/linkwatch [arch] [outdir]
# arch defaults to the host's dpkg architecture (amd64, arm64, armhf).
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
bin=${1:?path to linkwatch binary}
arch=${2:-$(dpkg --print-architecture)}
out=${3:-$root/target/deb}
version=$(sh "$root/packaging/deb-version.sh")
# The file name has the tag form of the version (1.0.0-rc.1): GitHub renames `~` in a release
# asset name, so a name with `~` would not match SHA256SUMS.txt or the install lines. Only the
# control Version has `~` (dpkg order). Cargo versions have no `~`, so this undoes deb-version.sh.
file_version=$(printf '%s\n' "$version" | tr '~' '-')
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT

sh "$root/packaging/stage.sh" "$bin" "$stage"

mkdir -p "$stage/DEBIAN"
for f in preinst postinst prerm postrm; do install -m 0755 "$root/packaging/deb/$f" "$stage/DEBIAN/$f"; done
printf '/etc/linkwatch/linkwatch.toml\n/etc/sysctl.d/90-linkwatch.conf\n' > "$stage/DEBIAN/conffiles"
size=$(du -sk "$stage" | cut -f1)
cat > "$stage/DEBIAN/control" <<CTL
Package: linkwatch
Version: $version
Architecture: $arch
Maintainer: OlehDzhumyk <93152974+OlehDzhumyk@users.noreply.github.com>
Installed-Size: $size
Depends: adduser | passwd
Section: net
Priority: optional
Homepage: https://github.com/OlehDzhumyk/linkwatch
Description: per-second network path monitor
 Finds out whether connection drops come from Wi-Fi, the router, the line
 or the internet. Probes each interface every second, records JSON Lines,
 serves a web UI and writes incident reports. PolyForm Shield 1.0.0 license.
CTL
mkdir -p "$out"
deb="$out/linkwatch_${file_version}_${arch}.deb"
dpkg-deb --root-owner-group --build "$stage" "$deb" >/dev/null
echo "$deb"
