#!/bin/sh
# Table test of packaging/publish-release.sh with a stub `gh` (no network, no GitHub writes),
# then of the .deb file name and control Version that packaging/build-deb.sh makes (task 0511).
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/bin"
# dist <name> <variant>: the release folder of one row. ok: SHA256SUMS.txt lists every file;
# tilde: a .deb name with `~` (GitHub renames it); stale: SHA256SUMS.txt lists a name not uploaded.
dist() {
  d="$work/dist-$1"; mkdir -p "$d"
  touch "$d/linkwatch_1.0.0_arm64.deb" "$d/linkwatch_1.0.0_linux_arm64.tar.gz"
  case $2 in tilde) touch "$d/linkwatch_1.0.0~rc.1_amd64.deb" ;; esac
  (cd "$d" && sha256sum -- * > SHA256SUMS.txt)
  case $2 in stale) echo "0000  linkwatch_1.0.0~rc.1_amd64.deb" >> "$d/SHA256SUMS.txt" ;; esac
}
cat > "$work/bin/gh" <<'STUB'
#!/bin/sh
echo "$*" >> "$STUB_LOG"
case "$1 $2" in
  "release view") [ "$STUB_EXISTS" = 1 ] ;;
  "run list")
    # The gate must ask for green runs of ci.yml on this commit, nothing broader.
    case "$*" in *"--workflow ci.yml"*"--commit abc"*"--status success"*) echo "$STUB_GREEN" ;; *) exit 9 ;; esac ;;
  "release create")
    case "$*" in *--clobber*) exit 9 ;; esac
    case "$*" in *"--verify-tag"*) ;; *) exit 9 ;; esac
    case "$*" in *"/linkwatch_1.0.0_arm64.deb"*) exit 0 ;; *) exit 9 ;; esac ;;
  *) echo "stub gh: unexpected $*" >&2; exit 9 ;;
esac
STUB
chmod +x "$work/bin/gh"
fails=0
# name | tag | release exists | green runs | files | want exit | want a create call (yes/no) | pre-release (yes/no)
while IFS='|' read -r name tag exists green files want create pre; do
  log="$work/$name.log"; : > "$log"
  dist "$name" "$files"
  rc=0
  PATH="$work/bin:$PATH" STUB_LOG="$log" STUB_EXISTS=$exists STUB_GREEN=$green GITHUB_SHA=abc \
    sh "$root/packaging/publish-release.sh" "$tag" "$work/dist-$name" > "$work/out" 2>&1 || rc=$?
  made=no; grep -q '^release create' "$log" && made=yes
  isp=no; grep -q '^release create.*--prerelease' "$log" && isp=yes
  if [ "$rc" != "$want" ] || [ "$made" != "$create" ] || [ "$isp" != "$pre" ]; then
    echo "FAIL $name: exit $rc (want $want), create $made (want $create), pre-release $isp (want $pre)"; cat "$work/out"; fails=$((fails + 1))
  fi
done <<'TABLE'
new release, green CI|v1.0.0|0|1|ok|0|yes|no
release exists|v1.0.0|1|1|ok|1|no|no
no green CI run|v1.0.0|0|0|ok|1|no|no
not a version tag|master|0|1|ok|2|no|no
pre-release tag|v1.0.0-rc.1|0|2|ok|0|yes|yes
gh answers no number|v1.0.0|0|oops|ok|1|no|no
asset name with tilde|v1.0.0-rc.1|0|1|tilde|1|no|no
sums list a name not uploaded|v1.0.0|0|1|stale|1|no|no
TABLE
[ "$fails" = 0 ] && echo "publish-release.test: 8 rows OK"

# build-deb.sh needs GNU install (-D); CI runs on Linux. Elsewhere (macOS) say so and stop.
if ! install --version >/dev/null 2>&1; then
  echo "publish-release.test: build-deb rows skipped: no GNU install (run on Linux)"; exit "$fails"
fi
# build-deb.sh in a copy of the tree with the Cargo.toml version of the row. Without dpkg-deb
# (not a Debian host) a stub writes the control file as the package, and the test reads its text.
mode="dpkg-deb -f"
if ! command -v dpkg-deb >/dev/null 2>&1; then
  mode="control text, no dpkg-deb"
  printf '#!/bin/sh\n[ "$2" = --build ] && cp "$3/DEBIAN/control" "$4"\n' > "$work/bin/dpkg-deb"
  chmod +x "$work/bin/dpkg-deb"
fi
control_version() {
  if [ -x "$work/bin/dpkg-deb" ]; then sed -n 's/^Version: //p' "$1"; else dpkg-deb -f "$1" Version; fi
}
# Cargo version | want .deb file name | want control Version
while IFS='|' read -r cargo want_file want_version; do
  t="$work/tree-$cargo"; mkdir -p "$t/docs"
  cp -R "$root/packaging" "$root/deploy" "$root/examples" "$root/README.md" "$root/LICENSE.md" "$t/"
  cp "$root/docs/FEATURES.md" "$t/docs/"
  printf '[package]\nname = "linkwatch"\nversion = "%s"\n' "$cargo" > "$t/Cargo.toml"
  printf 'bin\n' > "$t/linkwatch"
  deb=$(PATH="$work/bin:$PATH" sh "$t/packaging/build-deb.sh" "$t/linkwatch" amd64 "$t/out") || deb=build-failed
  got_version=$(control_version "$deb" 2>/dev/null || true)
  if [ "${deb##*/}" != "$want_file" ] || [ ! -f "$t/out/$want_file" ] || [ "$got_version" != "$want_version" ]; then
    echo "FAIL build-deb $cargo: file ${deb##*/} (want $want_file), Version '$got_version' (want $want_version)"
    fails=$((fails + 1))
  fi
  echo "$got_version" >> "$work/versions"
done <<'TABLE'
1.0.0|linkwatch_1.0.0_amd64.deb|1.0.0
1.0.0-rc.1|linkwatch_1.0.0-rc.1_amd64.deb|1.0.0~rc.1
TABLE
# dpkg must order the built candidate before the built release, or the upgrade is a downgrade.
release=$(sed -n 1p "$work/versions"); candidate=$(sed -n 2p "$work/versions")
if command -v dpkg >/dev/null 2>&1 && ! dpkg --compare-versions "$candidate" lt "$release"; then
  echo "FAIL dpkg does not order '$candidate' before '$release'"; fails=$((fails + 1))
fi
[ "$fails" = 0 ] && echo "publish-release.test: build-deb 2 rows OK ($mode)"
exit "$fails"
