#!/bin/sh
# Publish the GitHub release of a tag from the files in a folder (release.yml, task 0265).
#   packaging/publish-release.sh v1.2.3 dist-release
# Stops (exit 1) when the release exists already (a published release is never replaced) or
# when the commit has no green run of the CI workflow (a tag must not publish what CI rejects).
# A malformed tag exits 2. Needs `gh` with GH_TOKEN. Rollback: docs/ops/release.md.
set -eu
tag=${1:?tag, for example v1.2.3}
dir=${2:?folder with the release files}
sha=${GITHUB_SHA:-$(git rev-parse HEAD)}
if ! printf '%s\n' "$tag" | grep -Eqx 'v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?'; then
  echo "publish-release: '$tag' is not a v<major>.<minor>.<patch> tag"
  exit 2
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
# A tag with a suffix (v1.0.0-rc.1) is a pre-release: it never becomes "Latest" for users.
pre=
case $tag in *-*) pre=--prerelease ;; esac
# --verify-tag: never make a new tag when the pushed one is gone.
gh release create "$tag" "$dir"/* --title "linkwatch $tag" --generate-notes --verify-tag $pre
