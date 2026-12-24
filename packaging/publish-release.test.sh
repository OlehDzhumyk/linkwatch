#!/bin/sh
# Table test of packaging/publish-release.sh with a stub `gh` (no network, no GitHub writes),
# then of the .deb file name and control Version that packaging/build-deb.sh makes (task 0511)
# and of packaging/check-deb.sh on it (task 0574),
# then of the .rpm of packaging/build-rpm.sh and of packaging/check-rpm.sh (task 0406).
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/bin"
# dist <name> <variant> <version>: the release folder of one row. ok: all six packages, and
# SHA256SUMS.txt lists each; tilde: a .deb name with `~` (GitHub renames it); stale: SHA256SUMS.txt
# lists a name not uploaded; unlisted: it does not list one .rpm; no-rpm: one .rpm was not built;
# old: the .rpm of an older version is there too.
dist() {
  d="$work/dist-$1"; mkdir -p "$d"
  touch "$d/linkwatch_$3_amd64.deb" "$d/linkwatch_$3_arm64.deb" \
    "$d/linkwatch_$3.x86_64.rpm" "$d/linkwatch_$3.aarch64.rpm" \
    "$d/linkwatch_$3_linux_amd64.tar.gz" "$d/linkwatch_$3_linux_arm64.tar.gz"
  case $2 in
    tilde) touch "$d/linkwatch_1.0.0~rc.1_amd64.deb" ;;
    no-rpm) rm "$d/linkwatch_$3.aarch64.rpm" ;;
    old) touch "$d/linkwatch_0.9.0.x86_64.rpm" ;;
  esac
  (cd "$d" && sha256sum -- * > SHA256SUMS.txt)
  case $2 in
    stale) echo "0000  linkwatch_1.0.0~rc.1_amd64.deb" >> "$d/SHA256SUMS.txt" ;;
    unlisted) grep -v 'aarch64\.rpm$' "$d/SHA256SUMS.txt" > "$work/sums"; mv "$work/sums" "$d/SHA256SUMS.txt" ;;
  esac
}
cat > "$work/bin/gh" <<'STUB'
#!/bin/sh
echo "$*" >> "$STUB_LOG"
case "$1 $2" in
  "release view") [ "$STUB_EXISTS" = 1 ] ;;
  "run list")
    case "$*" in
      # The gate must ask for green runs of ci.yml on this commit, nothing broader.
      *"--workflow ci.yml"*"--commit abc"*"--status success"*) echo "$STUB_GREEN" ;;
      # macOS runs (task 0764): as GitHub does, only the runs of the commit asked for, or of all commits.
      *"--workflow macos.yml"*)
        [ "$STUB_MACOS" != error ] || exit 1
        id=0
        for run in $STUB_MACOS; do
          id=$((id + 1)); rest=${run#*/}
          case "$* " in *"--commit ${run%%/*} "*) ;; *"--commit "*) continue ;; esac
          echo "$id ${rest%%/*} ${rest#*/}"
        done ;;
      *) exit 9 ;;
    esac ;;
  "release create")
    case "$*" in *--clobber*) exit 9 ;; esac
    case "$*" in *"--verify-tag"*) ;; *) exit 9 ;; esac
    for f in "_$STUB_VER"_arm64.deb "_$STUB_VER.x86_64.rpm" "_$STUB_VER.aarch64.rpm" SHA256SUMS.txt; do
      case "$*" in *"$f"*) ;; *) exit 9 ;; esac
    done ;;
  *) echo "stub gh: unexpected $*" >&2; exit 9 ;;
esac
STUB
chmod +x "$work/bin/gh"
fails=0
# macOS runs: `<commit>/<status>/<conclusion>` for each run, newest first; the release commit is `abc`.
# name | tag | release exists | green ci runs | macOS runs | files | want exit | want a create call (yes/no) | pre-release (yes/no) | text of the refusal
while IFS='|' read -r name tag exists green macos files want create pre text; do
  log="$work/$name.log"; : > "$log"
  ver=${tag#v}; [ "$tag" = master ] && ver=1.0.0
  dist "$name" "$files" "$ver"
  rc=0
  PATH="$work/bin:$PATH" STUB_LOG="$log" STUB_EXISTS=$exists STUB_GREEN=$green STUB_MACOS=$macos STUB_VER=$ver GITHUB_SHA=abc \
    sh "$root/packaging/publish-release.sh" "$tag" "$work/dist-$name" > "$work/out" 2>&1 || rc=$?
  made=no; grep -q '^release create' "$log" && made=yes
  isp=no; grep -q '^release create.*--prerelease' "$log" && isp=yes
  if [ "$rc" != "$want" ] || [ "$made" != "$create" ] || [ "$isp" != "$pre" ] || { [ -n "$text" ] && ! grep -q "$text" "$work/out"; }; then
    echo "FAIL $name: exit $rc (want $want), create $made (want $create), pre-release $isp (want $pre), want the text '$text'"; cat "$work/out"; fails=$((fails + 1))
  elif [ "$made" = yes ] && ! grep -q '^run list --workflow macos\.yml --commit abc ' "$log"; then
    echo "FAIL $name: published, and nobody asked for the macOS run of the commit"; fails=$((fails + 1))
  fi
done <<'TABLE'
new release, green CI|v1.0.0|0|1|abc/completed/success|ok|0|yes|no|
release exists|v1.0.0|1|1|abc/completed/success|ok|1|no|no|it is not replaced
no green CI run|v1.0.0|0|0|abc/completed/success|ok|1|no|no|no green CI run
not a version tag|master|0|1|abc/completed/success|ok|2|no|no|is not a v
pre-release tag|v1.0.0-rc.1|0|2|abc/completed/success|ok|0|yes|yes|
gh answers no number|v1.0.0|0|oops|abc/completed/success|ok|1|no|no|unexpected answer
asset name with tilde|v1.0.0-rc.1|0|1|abc/completed/success|tilde|1|no|no|GitHub renames
sums list a name not uploaded|v1.0.0|0|1|abc/completed/success|stale|1|no|no|SHA256SUMS.txt does not list
sums do not list an rpm|v1.0.0|0|1|abc/completed/success|unlisted|1|no|no|SHA256SUMS.txt does not list
an rpm was not built|v1.0.0|0|1|abc/completed/success|no-rpm|1|no|no|exactly the packages of v1.0.0
an rpm of an older version|v1.0.0|0|1|abc/completed/success|old|1|no|no|exactly the packages of v1.0.0
macOS run missing|v1.0.0|0|1||ok|1|no|no|no green macOS run on abc: there is no run
macOS run cancelled|v1.0.0|0|1|abc/completed/cancelled|ok|1|no|no|no green macOS run on abc: run 1 completed cancelled
macOS run queued|v1.0.0|0|1|abc/queued/|ok|1|no|no|no green macOS run on abc: run 1 queued
macOS run in progress|v1.0.0|0|1|abc/in_progress/|ok|1|no|no|no green macOS run on abc: run 1 in_progress
macOS run red|v1.0.0|0|1|abc/completed/failure|ok|1|no|no|no green macOS run on abc: run 1 completed failure
macOS run skipped|v1.0.0|0|1|abc/completed/skipped|ok|1|no|no|no green macOS run on abc: run 1 completed skipped
macOS run green on another commit|v1.0.0|0|1|def/completed/success|ok|1|no|no|no green macOS run on abc: there is no run
macOS runs cancelled and red|v1.0.0|0|1|abc/completed/cancelled abc/completed/failure|ok|1|no|no|run 2 completed failure
gh does not answer for macOS|v1.0.0|0|1|error|ok|1|no|no|cannot read the macOS runs
macOS run green on this commit|v1.0.0|0|1|abc/completed/success|ok|0|yes|no|
macOS runs green after red|v1.0.0|0|1|abc/completed/success abc/completed/failure|ok|0|yes|no|
macOS runs red after green|v1.0.0|0|1|abc/completed/failure abc/completed/success|ok|0|yes|no|
TABLE
[ "$fails" = 0 ] && echo "publish-release.test: 23 rows OK"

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
  elif [ "$mode" = "dpkg-deb -f" ] && ! sh "$t/packaging/check-deb.sh" "$deb" > "$work/out" 2>&1; then
    echo "FAIL check-deb rejects the package of $cargo:"; cat "$work/out"; fails=$((fails + 1))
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
# check-deb must reject each menu entry of this table (task 0574): sed on linkwatch.desktop | message.
if [ "$mode" = "dpkg-deb -f" ]; then
  n=0
  while IFS='|' read -r edit message; do
    n=$((n + 1)); t="$work/tree-1.0.0"
    sed "$edit" "$root/packaging/linkwatch.desktop" > "$t/packaging/linkwatch.desktop"
    deb=$(sh "$t/packaging/build-deb.sh" "$t/linkwatch" amd64 "$t/out")
    rc=0; sh "$t/packaging/check-deb.sh" "$deb" > "$work/out" 2>&1 || rc=$?
    if [ "$rc" != 1 ] || ! grep -q "$message" "$work/out"; then
      echo "FAIL check-deb on a menu entry with '$edit': exit $rc"; cat "$work/out"; fails=$((fails + 1))
    fi
  done <<'TABLE'
s/^Exec=/Exec=sudo /|does not run exactly
s/^Exec=.*/&open?code=1/|does not run exactly
/^TryExec=/d|has no TryExec
TABLE
  [ "$fails" = 0 ] && echo "publish-release.test: check-deb $n menu rows OK"
else
  echo "publish-release.test: check-deb rows skipped: no dpkg-deb"
fi

# The .rpm rows need the real rpm tools: there is no useful stub for the package format.
for tool in rpmbuild rpm rpm2cpio cpio; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    echo "publish-release.test: rpm rows skipped: no $tool"; exit "$fails"
  fi
done
# tree <folder>: a copy of the files that the packages take, with version 1.0.0.
tree() {
  mkdir -p "$1/docs"
  cp -R "$root/packaging" "$root/deploy" "$root/examples" "$root/README.md" "$root/LICENSE.md" "$1/"
  cp "$root/docs/FEATURES.md" "$1/docs/"
  printf '[package]\nname = "linkwatch"\nversion = "%s"\n' "${2:-1.0.0}" > "$1/Cargo.toml"
  printf 'bin\n' > "$1/linkwatch"
}
rpm_of() { sh "$1/packaging/build-rpm.sh" "$1/linkwatch" "$2" "$1/out" || echo build-failed; }
# Cargo version | arch given | want .rpm file name | want Version
while IFS='|' read -r cargo arch want_file want_version; do
  t="$work/rpm-$cargo"; tree "$t" "$cargo"
  pkg=$(rpm_of "$t" "$arch")
  got_version=$(rpm -qp --nosignature --qf '%{VERSION}' "$pkg" 2>/dev/null || true)
  if [ "${pkg##*/}" != "$want_file" ] || [ "$got_version" != "$want_version" ]; then
    echo "FAIL build-rpm $cargo: file ${pkg##*/} (want $want_file), Version '$got_version' (want $want_version)"
    fails=$((fails + 1))
  elif ! sh "$t/packaging/check-rpm.sh" "$pkg" > "$work/out" 2>&1; then
    echo "FAIL check-rpm rejects the package of $cargo:"; cat "$work/out"; fails=$((fails + 1))
  fi
done <<'TABLE'
1.0.0|x86_64|linkwatch_1.0.0.x86_64.rpm|1.0.0
1.0.0-rc.1|arm64|linkwatch_1.0.0-rc.1.aarch64.rpm|1.0.0~rc.1
TABLE
# rpm must order the candidate before the release, or the upgrade is a downgrade.
order=$(rpm --eval '%{lua:print(rpm.vercmp("1.0.0~rc.1", "1.0.0"))}')
[ "$order" = -1 ] || { echo "FAIL rpm does not order 1.0.0~rc.1 before 1.0.0: $order"; fails=$((fails + 1)); }
# check-rpm must reject a package without one of these files, and name the file.
for gone in linkwatch.service linkwatch.desktop 90-linkwatch.conf; do
  t="$work/without-$gone"; tree "$t"
  case $gone in
    linkwatch.service) path=/usr/lib/systemd/system/$gone; printf '\nrm "$stage%s"\n' "$path" >> "$t/packaging/stage.sh" ;;
    linkwatch.desktop) path=/usr/share/applications/$gone; printf '\nrm "$stage%s"\n' "$path" >> "$t/packaging/stage.sh" ;;
    *) path=/etc/sysctl.d/$gone; printf '\nrm "$stage%s"\n' "$path" >> "$t/packaging/stage.sh" ;;
  esac
  sed "\\#^%.*$path\$#d" "$root/packaging/rpm/linkwatch.spec" > "$t/packaging/rpm/linkwatch.spec"
  pkg=$(rpm_of "$t" x86_64)
  rc=0; sh "$t/packaging/check-rpm.sh" "$pkg" > "$work/out" 2>&1 || rc=$?
  if [ ! -f "$pkg" ] || [ "$rc" != 1 ] || ! grep -q "^< .* $path\$" "$work/out"; then
    echo "FAIL check-rpm on a package without $gone: exit $rc"; cat "$work/out"; fails=$((fails + 1))
  fi
done
[ "$fails" = 0 ] && echo "publish-release.test: rpm 5 rows OK"
exit "$fails"
