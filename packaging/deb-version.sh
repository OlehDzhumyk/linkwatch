#!/bin/sh
# Print the .deb version of the package: the version of the root Cargo.toml, with `~` for `-`.
#   packaging/deb-version.sh
# Debian order: a pre-release suffix sorts before the release only with `~` (1.0.0~rc.1 < 1.0.0);
# with `-` dpkg reads it as a revision, and the upgrade from the candidate to 1.0.0 is a downgrade.
# build-deb.sh names the package with it and check-deb.sh checks the package against it.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -1)
[ -n "$version" ] || { echo "deb-version: no version in $root/Cargo.toml" >&2; exit 1; }
printf '%s\n' "$version" | tr '-' '~'
