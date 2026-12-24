#!/bin/sh
# Publish the GitHub release of a tag from the files in a folder (release.yml, task 0265).
#   packaging/publish-release.sh v1.2.3 dist-release
# Stops (exit 1) when the release exists already (a published release is never replaced) or
# when the commit has no green run of the CI workflow (a tag must not publish what CI rejects),
# or when the commit has no green run of the macOS workflow (task 0764),
# or when an asset name would change on upload or differ from SHA256SUMS.txt,
# or when the folder does not hold exactly the packages of this version (task 0582).
# A malformed tag exits 2. Needs `gh` with GH_TOKEN. Rollback: docs/ops/release.md.
set -eu
tag=${1:?tag, for example v1.2.3}
dir=${2:?folder with the release files}
sha=${GITHUB_SHA:-$(git rev-parse HEAD)}
if ! printf '%s\n' "$tag" | grep -Eqx 'v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?'; then
  echo "publish-release: '$tag' is not a v<major>.<minor>.<patch> tag"
  exit 2
fi
# GitHub renames a character other than [A-Za-z0-9._-] in an asset name (`~` becomes `.`), and
# then the served name differs from SHA256SUMS.txt and the install lines (task 0511).
for f in "$dir"/*; do
  name=${f##*/}
  if ! printf '%s\n' "$name" | grep -Eqx '[A-Za-z0-9._-]+'; then
    echo "publish-release: '$name' has a character that GitHub renames in an asset name"
    exit 1
  fi
done
# SHA256SUMS.txt must list exactly the other files that are uploaded, by the same names.
listed=$(sed 's/^[0-9a-f]* [ *]//' "$dir/SHA256SUMS.txt" 2>/dev/null | sort)
present=$(cd "$dir" && ls -1 | grep -vx 'SHA256SUMS.txt' | sort)
if [ ! -f "$dir/SHA256SUMS.txt" ] || [ "$listed" != "$present" ]; then
  echo "publish-release: SHA256SUMS.txt does not list exactly the files of $dir"
  exit 1
fi
# Exactly these packages: a build that lost one must not be published, and no older one may stay.
ver=${tag#v}
wanted=$(sort <<LIST
linkwatch_${ver}_amd64.deb
linkwatch_${ver}_arm64.deb
linkwatch_${ver}.x86_64.rpm
linkwatch_${ver}.aarch64.rpm
linkwatch_${ver}_linux_amd64.tar.gz
linkwatch_${ver}_linux_arm64.tar.gz
LIST
)
if [ "$present" != "$wanted" ]; then
  echo "publish-release: $dir does not hold exactly the packages of $tag"
  printf 'wanted:\n%s\nin the folder:\n%s\n' "$wanted" "$present"
  exit 1
fi
if gh release view "$tag" >/dev/null 2>&1; then
  echo "publish-release: release $tag exists; it is not replaced (docs/ops/release.md)"
  exit 1
fi
green=$(gh run list --workflow ci.yml --commit "$sha" --status success --json databaseId --jq length)
case $green in ''|*[!0-9]*) echo "publish-release: unexpected answer from gh run list: '$green'"; exit 1 ;; esac
if [ "$green" -lt 1 ]; then
  echo "publish-release: no green CI run on $sha; push the commit to master and wait for CI first"
  exit 1
fi
# One finished green macOS run on exactly this commit (task 0764): the run is not part of CI, because
# GitHub often has no macOS runner. A red run beside the green one does not stop the release: the
# commit, Cargo.lock and the toolchain are the same, so the code did compile.
macos=$(gh run list --workflow macos.yml --commit "$sha" --limit 100 --json databaseId,status,conclusion \
  --jq '.[] | "\(.databaseId) \(.status) \(.conclusion)"') || {
  echo "publish-release: cannot read the macOS runs of $sha (gh run list --workflow macos.yml)"
  exit 1
}
if ! printf '%s\n' "$macos" | grep -Eqx '[0-9]+ completed success'; then
  found="there is no run"
  [ -z "$macos" ] || found=$(printf '%s\n' "$macos" | sed 's/^/run /; s/ *$//' | paste -s -d , -)
  echo "publish-release: no green macOS run on $sha: $found"
  echo "start it and wait: gh workflow run macos.yml --ref <branch or tag at this commit> (docs/ops/release.md)"
  exit 1
fi
# A tag with a suffix (v1.0.0-rc.1) is a pre-release: it never becomes "Latest" for users.
pre=
case $tag in *-*) pre=--prerelease ;; esac
# --verify-tag: never make a new tag when the pushed one is gone.
gh release create "$tag" "$dir"/* --title "linkwatch $tag" --generate-notes --verify-tag $pre
