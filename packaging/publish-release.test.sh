#!/bin/sh
# Table test of packaging/publish-release.sh with a stub `gh` (no network, no GitHub writes).
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/bin" "$work/dist"
touch "$work/dist/linkwatch_1.0.0_arm64.deb"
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
# name | tag | release exists | green runs | want exit | want a create call (yes/no) | pre-release (yes/no)
while IFS='|' read -r name tag exists green want create pre; do
  log="$work/$name.log"; : > "$log"
  rc=0
  PATH="$work/bin:$PATH" STUB_LOG="$log" STUB_EXISTS=$exists STUB_GREEN=$green GITHUB_SHA=abc \
    sh "$root/packaging/publish-release.sh" "$tag" "$work/dist" > "$work/out" 2>&1 || rc=$?
  made=no; grep -q '^release create' "$log" && made=yes
  isp=no; grep -q '^release create.*--prerelease' "$log" && isp=yes
  if [ "$rc" != "$want" ] || [ "$made" != "$create" ] || [ "$isp" != "$pre" ]; then
    echo "FAIL $name: exit $rc (want $want), create $made (want $create), pre-release $isp (want $pre)"; cat "$work/out"; fails=$((fails + 1))
  fi
done <<'TABLE'
new release, green CI|v1.0.0|0|1|0|yes|no
release exists|v1.0.0|1|1|1|no|no
no green CI run|v1.0.0|0|0|1|no|no
not a version tag|master|0|1|2|no|no
pre-release tag|v1.0.0-rc.1|0|2|0|yes|yes
gh answers no number|v1.0.0|0|oops|1|no|no
TABLE
[ "$fails" = 0 ] && echo "publish-release.test: 6 rows OK"
exit "$fails"
