#!/bin/sh
# Tests for merge.sh in a scratch repository with a bare origin and agent worktrees. A stub
# scripts/ci.sh fails when the merged tree has a file named RED, and then leaves gen.ts behind. No Docker, no network.
# CI runs it (scripts/ci.sh, .github/workflows/ci.yml). By hand: sh .claude/skills/merge-agent/merge.test.sh
set -u
# An exported CI_HOST would make the tests call the device CI (task 0248).
unset CI_HOST
here=$(cd "$(dirname "$0")" && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
fail=0 count=0
export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@example.invalid GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@example.invalid
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1 TMPDIR="$tmp"
r="$tmp/repo"
q() { "$@" >/dev/null 2>&1; }

git init -q --bare "$tmp/origin.git"
git init -q -b master "$r"
cd "$r" || exit 1
mkdir -p scripts src testdata/golden/local-a
printf 'if [ -e RED ]; then echo g >gen.ts; echo red; exit 1; fi\necho "ci: ok"\n' >scripts/ci.sh
printf '#[test]\nfn a() {}\n#[test]\nfn b() {}\n' >src/lib.rs
echo 'testdata/golden/local-*' >.gitignore
echo old >testdata/golden/local-a/expect.json
printf '# Changelog\n\n## Unreleased\n' >CHANGELOG.md
q git add -A && q git commit -m base && q git remote add origin "$tmp/origin.git" && q git push -q origin master

# agent BRANCH CMD...: a worktree for BRANCH under .claude/worktrees, then CMD runs in it; commits.
agent() {
  b=$1; shift
  w="$r/.claude/worktrees/$b"
  q git worktree add -b "$b" "$w"
  q git worktree lock "$w"
  mkdir -p "$w/testdata/golden/local-a"
  (cd "$w" && sh -c "$*" && git add -A && git commit -qm "$b") >/dev/null 2>&1
}
# run LABEL WANT ARGS...: merge.sh exit code
run() {
  label=$1 want=$2; shift 2
  count=$((count + 1))
  sh "$here/merge.sh" "$@" >"$tmp/out" 2>&1
  got=$?
  [ "$got" = "$want" ] || { echo "FAIL (want $want, got $got): $label"; sed 's/^/  | /' "$tmp/out"; fail=1; }
}
expect() { # LABEL CONDITION
  count=$((count + 1))
  sh -c "$2" || { echo "FAIL: $1"; fail=1; }
}

printf 'Repository: x.\nFiles you own: `src/new.rs`, `docs/*`\n  and `src/web`.\nVerify: ci.\n' >"$tmp/brief"

# 1. A file outside "Files you own" stops before the merge.
agent own 'echo x >src/other.rs'
head=$(git rev-parse HEAD)
run 'file outside ownership' 1 own --owns "$tmp/brief"
expect 'ownership stop leaves master' "[ \"\$(git -C '$r' rev-parse HEAD)\" = '$head' ] && grep -q 'src/other.rs' '$tmp/out'"
run 'brief without backticks' 1 own --owns /dev/null

# 2. Removed tests stop before the merge.
agent tests 'printf "#[test]\nfn a() {}\n" >src/lib.rs'
run 'removes a test' 1 tests
expect 'test stop leaves master' "[ \"\$(git -C '$r' rev-parse HEAD)\" = '$head' ]"

# 3. Red CI undoes the merge: HEAD, new untracked files, copied local golden files.
agent red 'echo x >RED && echo new >testdata/golden/local-a/expect.json'
echo keep >"$r/owner-notes.txt"
run 'red CI' 1 red
expect 'red CI resets HEAD' "[ \"\$(git -C '$r' rev-parse HEAD)\" = '$head' ]"
expect 'red CI restores local golden' "grep -qx old '$r/testdata/golden/local-a/expect.json'"
expect 'red CI removes files that CI made' "[ ! -e '$r/gen.ts' ]"
expect 'red CI keeps older untracked files' "[ -f '$r/owner-notes.txt' ]"
expect 'red CI keeps the worktree' "[ -d '$r/.claude/worktrees/red' ]"
rm -f "$r/owner-notes.txt"

# 4. Green: owned files, merged, pushed, locked worktree removed, branch deleted, golden copied.
agent ok 'mkdir -p docs src/web && echo x >src/new.rs && echo d >docs/a.md && echo w >src/web/b.ts && echo new >testdata/golden/local-a/expect.json'
run 'green merge' 0 ok --owns "$tmp/brief"
expect 'green merge pushed' "[ \"\$(git -C '$tmp/origin.git' rev-parse master)\" = \"\$(git -C '$r' rev-parse HEAD)\" ]"
expect 'green merge removed the locked worktree' "[ ! -d '$r/.claude/worktrees/ok' ]"
expect 'green merge deleted the branch' "! git -C '$r' rev-parse -q --verify refs/heads/ok"
expect 'green merge copied local golden' "grep -qx new '$r/testdata/golden/local-a/expect.json'"

# 5. Series: --no-ci, then --finish removes the locked worktree.
agent s1 'echo s >src/s1.rs'
run 'series --no-ci' 0 s1 --no-ci
run 'series --finish' 0 --finish
expect 'finish removed the locked worktree' "[ ! -d '$r/.claude/worktrees/s1' ]"

[ "$fail" = 0 ] && echo "merge tests: $count ok"
exit "$fail"
