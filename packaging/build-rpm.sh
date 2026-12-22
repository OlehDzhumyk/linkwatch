#!/bin/sh
# Build an .rpm from a compiled binary. Needs rpmbuild (Fedora: rpm-build; Debian: rpm).
#   packaging/build-rpm.sh target/release/linkwatch [arch] [outdir]
# arch is x86_64 or aarch64 (amd64 and arm64 mean the same); default: the host's.
# The files are those of the .deb (stage.sh). The scriptlets are the maintainer scripts of the
# .deb (packaging/deb/), after a few lines that turn the rpm argument into the dpkg arguments
# (packaging/rpm/post.sh also restores the config of an earlier removal and keeps a deleted sysctl
# file deleted; pre.sh prepares both).
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
bin=${1:?path to linkwatch binary}
arch=${2:-$(uname -m)}
out=${3:-$root/target/rpm}
case $arch in
  amd64) arch=x86_64 ;;
  arm64) arch=aarch64 ;;
  x86_64 | aarch64) ;;
  *) echo "build-rpm: unknown architecture '$arch' (x86_64 or aarch64)" >&2; exit 2 ;;
esac
# rpm orders `~` as dpkg does: 1.0.0~rc.1 < 1.0.0. The file name has the tag form (build-deb.sh).
version=$(sh "$root/packaging/deb-version.sh")
file_version=$(printf '%s\n' "$version" | tr '~' '-')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

sh "$root/packaging/stage.sh" "$bin" "$work/stage"

# scriptlet <name> <maintainer script> <first lines>
scriptlet() {
  { printf '%s\n' "$3"; sed '1{/^#!/d;}' "$root/packaging/deb/$2"; } > "$work/$1"
}
# rpm gives the count of installed versions after the step. %preun and %postun: 0 is a removal.
# rpm has no purge.
scriptlet pre preinst "$(cat "$root/packaging/rpm/pre.sh")"
scriptlet post postinst "$(cat "$root/packaging/rpm/post.sh")"
removal='if [ "$1" = 0 ]; then set -- remove; else set -- upgrade; fi'
scriptlet preun prerm "$removal"
scriptlet postun postrm "$removal"

# _buildhost: rpm records the host name of the builder; a public file must not have it.
rpmbuild -bb --quiet --target "$arch-linux" \
  --define "_topdir $work/top" \
  --define "_rpmdir $work/rpms" \
  --define "_buildhost linkwatch" \
  --define "lw_version $version" \
  --define "lw_stage $work/stage" \
  --define "lw_scripts $work" \
  "$root/packaging/rpm/linkwatch.spec" >&2
mkdir -p "$out"
rpm="$out/linkwatch_${file_version}.${arch}.rpm"
cp "$work/rpms/$arch"/*.rpm "$rpm"
echo "$rpm"
