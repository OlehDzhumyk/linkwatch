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
# Git reads $XDG_CONFIG_HOME/git/ignore (default ~/.config/git/ignore) even without a global
# config. A user ignore of .claude/ hid the worktrees on one machine only: CI failed, the Mac passed.
export XDG_CONFIG_HOME="$tmp/xdg"
r="$tmp/repo"
q() { "$@" >/dev/null 2>&1; }
# setup MESSAGE: commit all inputs on master; a failed commit stops the run (rows after it lie).
setup() { q git add -A && q git commit -m "$1" || { echo "FAIL: setup commit '$1'"; git add -A; exit 1; }; }

git init -q --bare "$tmp/origin.git"
git init -q -b master "$r"
cd "$r" || exit 1
mkdir -p scripts src testdata/golden/local-a
printf 'if [ -e RED ]; then echo g >gen.ts; echo red; exit 1; fi\necho "ci: ok"\n' >scripts/ci.sh
printf '#[test]\nfn a() {}\n#[test]\nfn b() {}\n' >src/lib.rs
printf '.claude/worktrees/\ntestdata/golden/local-*\n' >.gitignore
echo old >testdata/golden/local-a/expect.json
printf '# Changelog\n\n## Unreleased\n' >CHANGELOG.md
# Gate inputs (task 0277): a root Python test, two ratchet baselines, lint config, a Cargo.toml.
mkdir -p tools crates/c
echo 'def test_a(): pass' >test_a.py
printf '{\n  "fn_max": 80,\n  "functions": {\n    "src/a.rs::f": 90,\n    "src/a.rs::g": 95\n  }\n}\n' >tools/size-baseline.json
printf 'version = 1\n\n[rules."sleep"]\n"src/a.rs" = { count = 2, reason = "old", raised = "2026-12-01" }\n' >ratchet-baseline.toml
echo 'too-many-lines-threshold = 80' >clippy.toml
echo 'too-many-lines-threshold = 80' >crates/c/clippy.toml
# sh $ct DEP_VERSION CLIPPY_LEVEL LINTS_LINE: a root Cargo.toml.
ct="$tmp/cargo_toml.sh"
cat >"$ct" <<'EOS'
printf '[package]\nname = "x"\n\n[workspace.lints.clippy]\nunwrap_used = "%s"\n\n[dependencies]\nserde = "%s"\n\n[lints]\n%s\n\n[profile.release]\nlto = "thin"\n' "$2" "$1" "$3"
EOS
sh "$ct" 1.0.1 deny 'workspace = true' >Cargo.toml
setup base && q git remote add origin "$tmp/origin.git" && q git push -q origin master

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
q git worktree add -b stay "$r/.claude/worktrees/stay"
# A worktree whose branch ref is gone must not abort --finish after the push.
q git worktree add -b gone "$r/.claude/worktrees/gone"
q git update-ref -d refs/heads/gone
agent s1 'echo s >src/s1.rs'
run 'series --no-ci' 0 s1 --no-ci
run 'series --finish' 0 --finish
expect 'finish removed the locked worktree' "[ ! -d '$r/.claude/worktrees/s1' ]"
expect 'finish keeps a clean worktree of a branch at an old master commit' "[ -d '$r/.claude/worktrees/stay' ] && git -C '$r' rev-parse -q --verify refs/heads/stay"

# 6. A deleted root test_*.py stops before the merge (task 0277).
head=$(git rev-parse HEAD)
agent pydel 'rm test_a.py'
run 'deletes a root test_*.py' 1 pydel
expect 'python test stop leaves master' "[ \"\$(git -C '$r' rev-parse HEAD)\" = '$head' ] && grep -q 'test_a.py' '$tmp/out'"

# 7. An empty branch stops: no commits, or commits with no change.
q git branch empty0
run 'branch without commits' 1 empty0
q git branch empty1 "$(git commit-tree 'HEAD^{tree}' -p HEAD -m empty)"
run 'branch with an empty commit' 1 empty1
agent undo 'echo t >tmp.txt && git add tmp.txt && git commit -qm add && rm tmp.txt'
run 'branch whose commits cancel out' 1 undo
expect 'empty stop leaves master' "[ \"\$(git -C '$r' rev-parse HEAD)\" = '$head' ] && grep -q 'changes no file' '$tmp/out'"

# 8. A raised ratchet baseline stops; a lowered one passes; the owner's flag lets a raise pass.
agent bj "printf '{\n  \"fn_max\": 80,\n  \"functions\": {\n    \"src/a.rs::f\": 91,\n    \"src/a.rs::g\": 95\n  }\n}\n' >tools/size-baseline.json"
run 'raises a JSON baseline entry' 1 bj
expect 'baseline stop names the entry' "grep -q 'src/a.rs::f' '$tmp/out'"
agent bn "printf '{\n  \"fn_max\": 80,\n  \"functions\": {\n    \"src/a.rs::f\": 90,\n    \"src/a.rs::g\": 95,\n    \"src/b.rs::h\": 81\n  }\n}\n' >tools/size-baseline.json"
run 'adds a JSON baseline entry' 1 bn
agent bm "printf '{\n  \"fn_max\": 85,\n  \"functions\": {\n    \"src/a.rs::f\": 90,\n    \"src/a.rs::g\": 95\n  }\n}\n' >tools/size-baseline.json"
run 'raises a JSON baseline limit' 1 bm
agent bt "printf 'version = 1\n\n[rules.\"sleep\"]\n\"src/a.rs\" = { count = 3, reason = \"old\", raised = \"2026-12-01\" }\n' >ratchet-baseline.toml"
run 'raises a TOML baseline count' 1 bt
expect 'baseline stop leaves master' "[ \"\$(git -C '$r' rev-parse HEAD)\" = '$head' ]"
agent bl "printf '{\n  \"fn_max\": 80,\n  \"functions\": {\n    \"src/a.rs::f\": 85\n  }\n}\n' >tools/size-baseline.json && printf 'version = 1\n\n[rules.\"sleep\"]\n\"src/a.rs\" = { count = 1, reason = \"new text\", raised = \"2026-12-06\" }\n' >ratchet-baseline.toml"
run 'lowers baselines' 0 bl
agent bt2 "printf 'version = 1\n\n[rules.\"sleep\"]\n\"src/a.rs\" = { count = 2, reason = \"new text\", raised = \"2026-12-06\" }\n' >ratchet-baseline.toml"
run 'raise with the owner flag' 0 bt2 --allow-baseline-raise

# 9. Lint or compiler config stops; a plain dependency bump passes; the owner's flag lets it pass.
head=$(git rev-parse HEAD)
agent l1 'echo "too-many-lines-threshold = 200" >clippy.toml'
run 'changes the root clippy.toml' 1 l1
expect 'config stop names the file' "grep -q 'clippy.toml' '$tmp/out'"
agent l2 'echo "too-many-lines-threshold = 200" >crates/c/clippy.toml'
run 'changes a crate clippy.toml' 1 l2
agent l3 'mkdir -p .cargo && echo "[build]" >.cargo/config.toml'
run 'adds .cargo/config.toml' 1 l3
agent l4 'echo "max_width = 200" >rustfmt.toml'
run 'adds rustfmt.toml' 1 l4
agent l5 "sh '$ct' 1.0.1 allow 'workspace = true' >Cargo.toml"
run 'changes [workspace.lints.clippy] in Cargo.toml' 1 l5
agent l6 "sh '$ct' 1.0.1 deny 'workspace = false' >Cargo.toml"
run 'changes [lints] in Cargo.toml' 1 l6
agent l7 "mkdir -p crates/c && printf '[package]\nname = \"c\"\n\n[lints.clippy]\nunwrap_used = \"allow\"\n' >crates/c/Cargo.toml"
run 'adds [lints.clippy] in a new crate Cargo.toml' 1 l7
expect 'config stop leaves master' "[ \"\$(git -C '$r' rev-parse HEAD)\" = '$head' ]"
agent d1 "sh '$ct' 1.0.2 deny 'workspace = true' >Cargo.toml"
run 'plain dependency bump' 0 d1
agent d2 "printf '[package]\nname = \"c\"\n\n[dependencies]\nserde = \"1\"\n' >crates/c/Cargo.toml"
run 'new crate Cargo.toml without lints' 0 d2
run 'config change with the owner flag' 0 l1 --allow-config-change

# Review round 1 (task 0277). put NAME: stdin to $tmp/f/NAME, for agents to copy.
mkdir -p "$tmp/f"
put() { cat >"$tmp/f/$1"; }
# More inputs on master: lint config to rename, test files, a file with a non-ASCII name.
mkdir -p .cargo tests
printf '[alias]\nx = "build"\n' >.cargo/config.toml
echo 'test("a", () => {});' >src/a.test.ts
echo x >src/other.rs
printf 'echo ok\n' >tests/b.test.sh
echo '#[test] fn u() {}' >"tests/ü x.rs"
setup 'round 1 inputs'
printf 'Repository: x.\nFiles you own: `src/moved.rs`, `docs/*`\nVerify: ci.\n' >"$tmp/brief2"

# 10. A rename is a delete and an add: each gate sees the old path.
head=$(git rev-parse HEAD)
agent rn1 'git mv clippy.toml notes.txt'
run 'renames clippy.toml away' 1 rn1
agent rn2 'git mv .cargo/config.toml .cargo/x.txt'
run 'renames .cargo/config.toml away' 1 rn2
agent rn3 'git mv test_a.py helper_a.py'
run 'renames a root test_*.py away' 1 rn3
agent rn4 'git mv src/a.test.ts src/a.ts'
run 'renames a .test.ts away' 1 rn4
agent rn5 'git mv src/other.rs src/moved.rs'
run 'renames an unowned file into an owned path' 1 rn5 --owns "$tmp/brief2"
expect 'rename stop names the old path' "grep -q 'src/other.rs' '$tmp/out'"
agent rn6 'rm tests/b.test.sh'
run 'deletes a .test.sh' 1 rn6
agent rn7 'rm "tests/ü x.rs"'
run 'deletes a test file with a non-ASCII name' 1 rn7
expect 'non-ASCII stop names the file' "grep -q 'tests/ü x.rs' '$tmp/out'"
agent sp1 'mkdir -p "src/ü x" && echo x >"src/ü x/y.rs"'
run 'unowned path with a space' 1 sp1 --owns "$tmp/brief2"
expect 'space stop names the file' "grep -q 'src/ü x/y.rs' '$tmp/out'"
expect 'rename stops leave master' "[ \"\$(git -C '$r' rev-parse HEAD)\" = '$head' ]"
agent sp2 'mkdir -p docs && echo d >"docs/a b ü.md"'
run 'owned path with a space' 0 sp2 --owns "$tmp/brief2"

# 11. Baselines are parsed as JSON or TOML; a parse error, an unknown shape, a symlink, a
# deleted or renamed baseline stop. On master: fn_max 80, src/a.rs::f 85; sleep count 2.
head=$(git rev-parse HEAD)
printf '{\n  "fn_max": 80,\n  "functions": {\n    "src/a.rs::f":\n      99\n  }\n}\n' | put nl.json
printf '{"fn_max": 80, "functions": {"src/a.rs::f": 9e2}}\n' | put exp.json
printf '{"fn_max": 80, "functions": {"src/a.rs::f": 85,}}\n' | put bad.json
printf '{"fn_max": 80, "functions": {"src/a.rs::f": true}}\n' | put bool.json
printf '{"functions": {"src/a.rs::f": 85}, "fn_max": 80}\n' | put ord.json
tomlb() { printf 'version = 1\n\n[rules."sleep"]\n"src/a.rs" = { %s }\n' "$1" | put "$2"; }
tomlb 'count = 1_00, reason = "x"' us.toml
tomlb 'count = +99, reason = "x"' plus.toml
tomlb 'count = 0x64, reason = "x"' hex.toml
tomlb 'reason = "count = 1", count = 5' rsn.toml
printf 'version = 1\nrules.sleep."src/a.rs" = { count = 3, reason = "x" }\n' | put inl.toml
tomlb 'count = 2, reason = "was \"foo\": 1 before"' q.toml
printf 'version = 1\n\n[rules."sleep"] # one rule\n"src/a.rs" = { count = 2, reason = "y" }\n' | put cmt.toml
n=0
for c in "nl.json:tools/size-baseline.json" "exp.json:tools/size-baseline.json" \
  "bad.json:tools/size-baseline.json" "bool.json:tools/size-baseline.json" \
  "us.toml:ratchet-baseline.toml" "plus.toml:ratchet-baseline.toml" "hex.toml:ratchet-baseline.toml" \
  "rsn.toml:ratchet-baseline.toml" "inl.toml:ratchet-baseline.toml"; do
  n=$((n + 1))
  agent "bx$n" "cp '$tmp/f/${c%%:*}' '${c#*:}'"
  run "baseline ${c%%:*} stops" 1 "bx$n"
done
agent bx10 'ln -sf ../ratchet-baseline.toml tools/size-baseline.json'
run 'baseline turned into a symlink' 1 bx10
agent bx11 'rm tools/size-baseline.json'
run 'deletes a baseline' 1 bx11
agent bx12 'git mv ratchet-baseline.toml notes.toml'
run 'renames a baseline away' 1 bx12
expect 'baseline stops leave master' "[ \"\$(git -C '$r' rev-parse HEAD)\" = '$head' ]"
agent bo1 "cp '$tmp/f/ord.json' tools/size-baseline.json"
run 'reordered JSON keys pass' 0 bo1
agent bo2 "cp '$tmp/f/q.toml' ratchet-baseline.toml"
run 'quoted key-like text in a reason passes' 0 bo2
agent bo3 "cp '$tmp/f/cmt.toml' ratchet-baseline.toml"
run 'comment after a TOML table header passes' 0 bo3

# 12. Lints in any valid TOML form; more config names; false stops that must pass.
head=$(git rev-parse HEAD)
pk='[package]\nname = "x"\n\n'
dp='[dependencies]\nserde = "1.0.2"\n\n'
pr='[profile.release]\nlto = "thin"\n'
printf "$pk"'[ workspace . lints . clippy ]\nunwrap_used = "allow"\n\n'"$dp"'[lints]\nworkspace = true\n\n'"$pr" | put c1
printf "$pk"'[workspace.lints.clippy]\nunwrap_used = "deny"\n\n'"$dp"'["lints"]\nworkspace = false\n\n'"$pr" | put c2
printf "$pk"'[workspace]\nlints.clippy.unwrap_used = "allow"\n\n'"$dp"'[lints]\nworkspace = true\n\n'"$pr" | put c3
printf 'workspace.lints.clippy.unwrap_used = "allow"\n'"$pk$dp"'[lints]\nworkspace = true\n\n'"$pr" | put c4
printf 'lints = { workspace = false }\n'"$pk"'[workspace.lints.clippy]\nunwrap_used = "deny"\n\n'"$dp$pr" | put c5
printf "$pk"'[package.metadata.cargo-machete]\nignored = ["serde"]\n\n[workspace.lints.clippy]\nunwrap_used = "deny"\n\n'"$dp"'[lints]\nworkspace = true\n\n'"$pr" | put c6
printf "$pk"'[workspace.lints.clippy\nunwrap_used = "deny"\n' | put c7
printf "$pk"'[ workspace.lints.clippy ] # same\nunwrap_used = "deny"\n\n[dependencies]\nserde = "1.0.2"\nlints = "1"\n\n[ lints ]\nworkspace = true\n\n'"$pr" | put ok1
for i in 1 2 3 4 5 6 7; do
  agent "cl$i" "cp '$tmp/f/c$i' Cargo.toml"
  run "Cargo.toml lints form c$i stops" 1 "cl$i"
done
agent cn1 'mkdir -p .config && echo "[profile.default]" >.config/nextest.toml'
run 'adds .config/nextest.toml' 1 cn1
agent cn2 'echo "[default]" >.typos.toml'
run 'adds .typos.toml' 1 cn2
agent cn3 'echo "disable=SC2016" >shellcheckrc'
run 'adds shellcheckrc' 1 cn3
expect 'lint stops leave master' "[ \"\$(git -C '$r' rev-parse HEAD)\" = '$head' ]"
agent ck1 "cp '$tmp/f/ok1' Cargo.toml"
run 'same lints in other syntax, a dependency named lints' 0 ck1
agent ck2 "mkdir -p crates/d && printf '[package]\\nname = \"d\"\\n\\n[lints]\\nworkspace = true\\n' >crates/d/Cargo.toml"
run 'new crate with [lints] workspace = true' 0 ck2

# 13. Final round (task 0277). More inputs on master: a test module file without attributes.
echo 'mod a;' >src/tests.rs
setup 'round 2 inputs'
head=$(git rev-parse HEAD)
printf '{"fn_max": 80, "functions": {"src/a.rs::f": "99999"}}\n' | put str.json
printf '{"fn_max": 80, "functions": {"src/a.rs::f": {"x": 1}}}\n' | put tbl.json
agent bs1 "cp '$tmp/f/str.json' tools/size-baseline.json"
run 'baseline number turned into a string' 1 bs1
agent bs2 "cp '$tmp/f/tbl.json' tools/size-baseline.json"
run 'baseline number turned into a table' 1 bs2
agent tr1 'rm src/tests.rs'
run 'deletes a tests.rs' 1 tr1
printf "$pk"'[ workspace.lints.clippy ]\nunwrap_used = "deny"\n\n[workspace.metadata.cargo-machete]\nignored = ["serde"]\n\n[dependencies]\nserde = "1.0.2"\nlints = "1"\n\n[ lints ]\nworkspace = true\n\n'"$pr" | put c8
agent cl8 "cp '$tmp/f/c8' Cargo.toml"
run 'adds [workspace.metadata.cargo-machete]' 1 cl8
# User git config must not hide a removed test: colour, an external diff, a textconv.
printf '#!/bin/sh\nexit 0\n' >"$tmp/f/nodiff.sh" && chmod +x "$tmp/f/nodiff.sh"
echo '*.rs diff=hide' >"$(git rev-parse --git-common-dir)/info/attributes"
for n in 1 2 3 4; do agent "cc$n" 'printf "#[test]\nfn a() {}\n" >src/lib.rs'; done
n=0
for c in 'color.ui always' 'color.diff always' "diff.external $tmp/f/nodiff.sh" 'diff.hide.textconv true'; do
  n=$((n + 1))
  q git config "${c%% *}" "${c#* }"
  run "removed test with git config ${c%% *}" 1 "cc$n"
  expect "removed-test stop with git config ${c%% *}" "grep -q 'removes 1 test attributes' '$tmp/out'"
  q git config --unset "${c%% *}"
done
q git config diff.external "$tmp/f/nodiff.sh"
q git branch emptyx "$(git commit-tree 'HEAD^{tree}' -p HEAD -m empty)"
run 'empty branch with diff.external' 1 emptyx
q git config --unset diff.external
rm -f "$(git rev-parse --git-common-dir)/info/attributes"
expect 'final-round stops leave master' "[ \"\$(git -C '$r' rev-parse HEAD)\" = '$head' ]"
# A branch named like a path in the main checkout.
agent src 'echo z >src/z.rs'
run 'branch named like a directory' 0 src

[ "$fail" = 0 ] && echo "merge tests: $count ok"
exit "$fail"
