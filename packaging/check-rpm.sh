#!/bin/sh
# Check an .rpm made by packaging/build-rpm.sh: it holds exactly the files of the table below (the
# paths of the .deb and of docs/INSTALL.md) with the right modes, the config files survive an
# upgrade, the unit and the scriptlets do not name /usr/local, and the scriptlets obey their test.
#   packaging/check-rpm.sh target/rpm/linkwatch_<version>.<arch>.rpm
# Needs rpm, rpm2cpio and cpio. Exit 1 names each failed check.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
rpm_file=${1:?path to .rpm}
rpm_file=$(cd "$(dirname "$rpm_file")" && pwd)/$(basename "$rpm_file")
version=$(sh "$root/packaging/deb-version.sh")
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
fail=0
bad() { echo "check-rpm: FAIL: $*"; fail=1; }
query() { rpm -qp --nosignature --qf "$1" "$rpm_file"; }

# mode, owner, group, flags (c config, n noreplace; - none), path. Directories are left out, and
# the flag d (documentation), which rpmbuild adds by itself below /usr/share/doc.
query '[%{FILEMODES:perms} %{FILEUSERNAME} %{FILEGROUPNAME} -%{FILEFLAGS:fflags} %{FILENAMES}\n]' \
  | grep -v '^d' | sed 's/ -d / - /' | LC_ALL=C sort -k5 > "$work/have"
LC_ALL=C sort -k5 > "$work/want" <<'TABLE'
-rwxr-xr-x root root - /usr/bin/linkwatch
-rw-r--r-- root root - /usr/lib/systemd/system/linkwatch.service
-rw-r--r-- root root - /usr/share/applications/linkwatch.desktop
-rw-r--r-- root root -cn /etc/sysctl.d/90-linkwatch.conf
-rw-r----- root root -cn /etc/linkwatch/linkwatch.toml
-rw-r--r-- root root - /usr/share/doc/linkwatch/README.md
-rw-r--r-- root root - /usr/share/doc/linkwatch/LICENSE.md
-rw-r--r-- root root - /usr/share/doc/linkwatch/FEATURES.md
-rw-r--r-- root root - /usr/share/doc/linkwatch/examples/linkwatch.toml
-rw-r--r-- root root - /usr/share/doc/linkwatch/examples/site.toml
TABLE
if ! diff "$work/want" "$work/have" > "$work/diff"; then
  bad "files differ (< wanted, > in the package):"
  grep '^[<>]' "$work/diff"
fi

mkdir "$work/root"
rpm2cpio "$rpm_file" | (cd "$work/root" && cpio -idm --quiet)
unit=$work/root/usr/lib/systemd/system/linkwatch.service
query '%{PREIN}\n' > "$work/pre"
query '%{POSTIN}\n' > "$work/post"
query '%{PREUN}\n' > "$work/preun"
query '%{POSTUN}\n' > "$work/postun"
if [ -f "$unit" ]; then
  if grep -n '/usr/local' "$unit" "$work/pre" "$work/post" "$work/preun" "$work/postun"; then
    bad "the unit or a scriptlet names /usr/local (the package installs under /usr)"
  fi
  grep -qx 'ExecStart=/usr/bin/linkwatch --config /etc/linkwatch/linkwatch.toml run' "$unit" \
    || bad "ExecStart is not /usr/bin/linkwatch ... run"
  doc=$(sed -n 's#^Documentation=file://##p' "$unit")
  [ -n "$doc" ] && [ -f "$work/root$doc" ] || bad "Documentation= names a file the package does not install: $doc"
fi

[ "$(query '%{VERSION}')" = "$version" ] || bad "Version is not $version (Cargo.toml)"
grep -q 'web token --new --yes --quiet' "$work/post" || bad "%post does not make the token file with the binary"
sh "$root/packaging/rpm/scriptlets.test.sh" "$work" "$unit" || bad "scriptlet table test (packaging/rpm/scriptlets.test.sh)"

[ "$fail" = 0 ] && echo "check-rpm: OK $rpm_file"
exit "$fail"
