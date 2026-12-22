#!/bin/sh
# Lint every tracked shell script with shellcheck: each file whose first line names sh or bash, with
# or without the ending .sh (packaging/deb/postinst has none).
# Used by the gate `shell` of `ak check host` (.agent-kit.toml) and by the job "hygiene" of
# .github/workflows/ci.yml. It fails when shellcheck is missing and when it finds no script.
#
# Level "warning" and up. Two codes are off, because the only finding of each is deliberate:
#   SC2174 `mkdir -p -m`: the mode is for the last folder only (packaging/deb/postinst).
#   SC2010 `ls | grep`: names with special characters were rejected before (publish-release.sh).
set -eu
cd "$(dirname "$0")/.."
# The names have no spaces: a new name with one makes shellcheck fail on a missing file.
files=$(git grep -nE '^#!.*[/ ](ba)?sh( |$)' | sed -n 's/:1:.*//p')
if [ -z "$files" ]; then echo "check-shell: found no shell script" >&2; exit 1; fi
# shellcheck disable=SC2086 # one word per file name
shellcheck --severity=warning --exclude=SC2174,SC2010 $files
echo "check-shell: ok ($(printf '%s\n' "$files" | wc -l | tr -d ' ') scripts)"
