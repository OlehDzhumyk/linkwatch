#!/bin/sh
# Test for tools/privacy-check.sh in a copy without git data (the branch that uses `find`), with
# two testdata/golden/local-* folders and a target/ folder: an unquoted glob in the find
# patterns once made `find` fail, and the check printed "clean" without scanning.
# CI runs it. By hand: sh tools/test_privacy_check.sh
set -u
here=$(cd "$(dirname "$0")" && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir -p "$tmp/tools" "$tmp/testdata/golden/local-a" "$tmp/testdata/golden/local-b" "$tmp/target/debug" "$tmp/src"
cp "$here/privacy-check.sh" "$tmp/tools/"
fail=0
GIT_CEILING_DIRECTORIES=$(dirname "$tmp")
export GIT_CEILING_DIRECTORIES
echo 'let p = "fine";' >"$tmp/src/a.txt"
sh "$tmp/tools/privacy-check.sh" >"$tmp/out" 2>&1 || { echo "FAIL: clean tree reported findings"; cat "$tmp/out"; fail=1; }
grep -q 'unknown primary' "$tmp/out" && { echo "FAIL: find failed on a glob"; fail=1; }
# Built at run time: the literal in this file would trip the check on the repository itself.
home=/Users
echo "let p = \"$home/realperson/x\";" >"$tmp/src/a.txt"
sh "$tmp/tools/privacy-check.sh" >"$tmp/out" 2>&1 && { echo "FAIL: a home path was not found"; cat "$tmp/out"; fail=1; }
[ "$fail" = 0 ] && echo "privacy-check tests: ok"
exit "$fail"
