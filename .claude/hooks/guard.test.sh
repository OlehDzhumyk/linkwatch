#!/bin/sh
# Table tests for the Claude Code hooks in this folder: guard-edit.sh (Read|Edit|Write),
# format-rs.sh and check-trailers.sh (PostToolUse), precompact-snapshot.sh (PreCompact),
# stop-verify.sh (Stop, SubagentStop). They feed sample hook JSON on stdin and compare the exit code.
# No compile, no network, no Docker: python3 and a POSIX shell only. CI runs it (scripts/ci.sh,
# .github/workflows/ci.yml). Run it by hand: sh .claude/hooks/guard.test.sh
set -u
here=$(cd "$(dirname "$0")" && pwd)
fail=0
count=0
wt=/w/.t3/worktrees/linkwatch/t3-task  # a fake agent worktree path: only the text matters
repo=/w/linkwatch                      # a fake main checkout

# json TOOL CWD KEY VALUE -> the hook JSON for one tool call
json() {
  python3 -I -c 'import json,sys; print(json.dumps({"tool_name": sys.argv[1], "cwd": sys.argv[2], "tool_input": {sys.argv[3]: sys.argv[4]}}))' "$@"
}

# check LABEL WANT SCRIPT INPUT [VAR=value ...]: run the hook with INPUT on stdin
check() {
  label=$1 want=$2 script=$3 input=$4
  shift 4
  count=$((count + 1))
  got=$(printf '%s' "$input" | env "$@" /bin/sh "$here/$script" >/dev/null 2>&1; echo $?)
  [ "$got" = "$want" ] || { echo "FAIL (want $want, got $got): $script: $label"; fail=1; }
}
edit_in() { check "$1" "$2" guard-edit.sh "$(json Edit "$3" file_path "$1")" ${4:+"$4"}; }

# --- guard-edit.sh: blocked --------------------------------------------------------------
edit_in "$repo/.env" 2 "$repo"
edit_in '.env.local' 2 "$wt"
edit_in "$repo/src/../.env" 2 "$repo"
# --- guard-edit.sh: allowed --------------------------------------------------------------
edit_in "$repo/testdata/golden/basic/expect.json" 0 "$repo"
edit_in 'tools/size-baseline.json' 0 "$wt"
edit_in "$repo/.github/workflows/ci.yml" 0 "$repo"
edit_in "$repo/src/main.rs" 0 "$repo"
edit_in "$repo/.env.example" 0 "$repo"
edit_in "$repo/src/env.rs" 0 "$repo"
edit_in '' 0 "$repo"
# --- guard-edit.sh: fails closed ---------------------------------------------------------
check 'not JSON' 2 guard-edit.sh 'this is not json'
check 'empty input' 2 guard-edit.sh ''
check 'no tool_input' 2 guard-edit.sh '{}'
check 'tool_input is null' 2 guard-edit.sh '{"tool_input":null}'
check 'file_path is a number' 2 guard-edit.sh '{"tool_input":{"file_path":5}}'
check 'no python3 or tools on PATH' 2 guard-edit.sh '{"tool_input":{"file_path":"/x/src/a.rs"}}' PATH=/nonexistent

# --- format-rs.sh: a fake rustfmt records its arguments ----------------------------------
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir "$tmp/bin"
printf '#!/bin/sh\necho "$@" >> "%s/calls"\n' "$tmp" >"$tmp/bin/rustfmt"
chmod +x "$tmp/bin/rustfmt"
: >"$tmp/a.rs"
: >"$tmp/notes.md"
fmt_calls() { if [ -f "$tmp/calls" ]; then cat "$tmp/calls"; fi; }
fmt_check() { # LABEL WANT_CALLS INPUT [VAR=value ...]
  label=$1 want=$2 input=$3
  shift 3
  count=$((count + 1))
  rm -f "$tmp/calls"
  printf '%s' "$input" | env "$@" /bin/sh "$here/format-rs.sh" >/dev/null 2>&1
  rc=$?
  [ "$rc" = 0 ] || { echo "FAIL (want exit 0, got $rc): format-rs.sh: $label"; fail=1; }
  [ "$(fmt_calls)" = "$want" ] || { echo "FAIL (want calls '$want', got '$(fmt_calls)'): format-rs.sh: $label"; fail=1; }
}
fmt_in() { fmt_check "$1" "$2" "$(json Edit "$repo" file_path "$1")" PATH="$tmp/bin:$PATH"; }
mkdir -p "$tmp/ws/c/src"
printf '[workspace]\nmembers = ["c"]\n[workspace.package]\nedition = "2021"\n' >"$tmp/ws/Cargo.toml"
printf '[package]\nname = "c"\nedition.workspace = true\n' >"$tmp/ws/c/Cargo.toml"
: >"$tmp/ws/c/src/b.rs"
fmt_in "$tmp/a.rs" "$tmp/a.rs"
fmt_in "$tmp/ws/c/src/b.rs" "--edition 2021 $tmp/ws/c/src/b.rs"
fmt_in "$tmp/notes.md" ""
fmt_in "$tmp/missing.rs" ""
fmt_check 'not JSON' "" 'this is not json' PATH="$tmp/bin:$PATH"
fmt_check 'no tool_input' "" '{}' PATH="$tmp/bin:$PATH"
fmt_check 'no rustfmt on PATH' "" "$(json Edit "$repo" file_path "$tmp/a.rs")" PATH=/nonexistent

# --- check-trailers.sh: a scratch repo with a master and a branch ------------------------
g="$tmp/repo"
mkdir -p "$g/tools" "$g/testdata/golden/x"
cp "$here/../../tools/check-trailers.py" "$g/tools/"
gq() { git -C "$g" -c user.name=t -c user.email=t@example.invalid -c commit.gpgsign=false "$@" >/dev/null 2>&1; }
gq init -q -b master && echo '{}' >"$g/testdata/golden/x/expect.json" && gq add -A && gq commit -qm base
gq checkout -qb task
tr_in() { check "$1" "$2" check-trailers.sh "$(json Bash "$g" command "$1")"; }
tr_in 'git commit -m clean branch' 0
echo '{"a":1}' >"$g/testdata/golden/x/expect.json" && gq commit -qam 'golden, no trailer'
tr_in 'git commit -m "golden, no trailer"' 2
tr_in "git -C $g merge task" 2
tr_in 'git status' 0
tr_in 'echo git commit is a phrase' 0
gq commit -q --amend -m 'golden' -m 'Golden-change: test reason'
tr_in 'git commit --amend' 0
# --- guard-edit.sh: a symlink does not hide a .env target (realpath) ---------------------
mkdir "$tmp/sec" && : >"$tmp/sec/.env" && : >"$tmp/sec/notes.txt"
ln -s "$tmp/sec/.env" "$tmp/sec/innocent.txt"
ln -s "$tmp/sec/.env" "$tmp/sec/.env.example"
edit_in "$tmp/sec/innocent.txt" 2 "$tmp"
edit_in 'sec/innocent.txt' 2 "$tmp"
edit_in "$tmp/sec/.env.example" 2 "$tmp"
edit_in "$tmp/sec/notes.txt" 0 "$tmp"
# --- a real linked worktree for the hooks below ---------------------------------------
gq worktree add -q -b agent "$tmp/wt2"
# --- precompact-snapshot.sh: writes to the git dir, keeps 5, never blocks ----------------
pc() { check "$1" 0 precompact-snapshot.sh "$2"; }
pc 'snapshot in the main checkout' "$(json PreCompact "$g" trigger auto)"
pc 'snapshot in a worktree' "$(json PreCompact "$tmp/wt2" trigger manual)"
count=$((count + 1))
grep -q '^## Snapshot ' "$g/.git/handoff-snapshot.md" && [ "$(git -C "$g" status --porcelain --untracked-files=all)" = "" ] ||
  { echo "FAIL: precompact-snapshot.sh: no snapshot in the git dir, or the tree is dirty"; fail=1; }
for _ in 1 2 3 4 5 6; do printf '%s' "$(json PreCompact "$g" trigger auto)" | sh "$here/precompact-snapshot.sh"; done
count=$((count + 1))
[ "$(grep -c '^## Snapshot ' "$g/.git/handoff-snapshot.md")" = 5 ] || { echo "FAIL: precompact-snapshot.sh keeps 5 snapshots"; fail=1; }
pc 'not JSON' 'this is not json'
pc 'not a repository' "$(json PreCompact /nonexistent trigger auto)"
pc 'no python3 on PATH' "$(json PreCompact "$g" trigger auto)" PATH=/nonexistent
check 'not JSON' 0 check-trailers.sh 'this is not json'
check 'no python3 on PATH' 0 check-trailers.sh "$(json Bash "$g" command 'git commit')" PATH=/nonexistent

# --- stop-verify.sh: only a linked worktree, red check -> 2, everything else -> 0 ---------
mkdir -p "$g/scripts" "$tmp/wt2/scripts"
printf '#!/bin/sh\necho "red: cause"\nexit 1\n' >"$g/scripts/verify-fast.sh"
printf '#!/bin/sh\nseq 1 40\necho "red: cause"\nexit 1\n' >"$tmp/wt2/scripts/verify-fast.sh"
stop_in() { check "$1" "$2" stop-verify.sh "$(json Stop "$3" cwd "$3")" TMPDIR="$tmp"; }
stop_in 'main checkout with a red script is skipped' 0 "$g"
stop_in 'worktree with a red script' 2 "$tmp/wt2"
count=$((count + 1))
stop_msg=$(json Stop "$tmp/wt2" cwd "$tmp/wt2" | TMPDIR="$tmp" sh "$here/stop-verify.sh" 2>&1 >/dev/null)
case "$stop_msg" in *"red: cause"*) ;; *) echo "FAIL: stop-verify.sh: the message lacks the end of the log"; fail=1 ;; esac
[ "$(printf '%s\n' "$stop_msg" | wc -l | tr -d ' ')" -le 32 ] || { echo "FAIL: stop-verify.sh: more than 30 log lines"; fail=1; }
printf '#!/bin/sh\necho green\n' >"$tmp/wt2/scripts/verify-fast.sh"
stop_in 'worktree with a green script' 0 "$tmp/wt2"
rm "$tmp/wt2/scripts/verify-fast.sh"
stop_in 'worktree without a script' 0 "$tmp/wt2"
printf '#!/bin/sh\nexit 1\n' >"$tmp/wt2/scripts/verify-fast.sh"
check 'unreadable input (not JSON)' 0 stop-verify.sh 'this is not json' TMPDIR="$tmp"
check 'empty input' 0 stop-verify.sh '' TMPDIR="$tmp"
check 'no python3 on PATH' 0 stop-verify.sh "$(json Stop "$tmp/wt2" cwd "$tmp/wt2")" PATH=/nonexistent

# --- stop-verify.sh: task 0181, the hook cannot trap an agent ----------------------------
# stop_json CWD SESSION ACTIVE [AGENT]: Stop (or SubagentStop with AGENT) input
stop_json() {
  python3 -I -c '
import json, sys
d = {"cwd": sys.argv[1], "session_id": sys.argv[2], "stop_hook_active": sys.argv[3] == "true"}
if sys.argv[4]:
    d["agent_id"] = sys.argv[4]
print(json.dumps(d))' "$1" "$2" "$3" "${4:-}"
}
stop_s() { check "$1" "$2" stop-verify.sh "$(stop_json "$tmp/wt2" "$3" "$4" "${5:-}")" TMPDIR="$tmp"; }
printf '#!/bin/sh\necho "red: cause"\nexit 1\n' >"$tmp/wt2/scripts/verify-fast.sh"
stop_s 'red check, stop_hook_active true: allowed at once' 0 s-active true
stop_s 'red check, stop_hook_active false: 1st block' 2 s-count false
stop_s 'red check: 2nd block in a row' 2 s-count false
stop_s 'red check: 3rd stop in a row is allowed' 0 s-count false
stop_s 'red check: the count starts again after the release' 2 s-count false
stop_s 'red check: another session has its own count' 2 s-other false
stop_s 'red check: a subagent has its own count' 2 s-count false reviewer-1
stop_s 'red check: a subagent 2nd block' 2 s-count false reviewer-1
stop_s 'red check: a subagent 3rd stop is allowed' 0 s-count false reviewer-1
stop_s 'red check, SubagentStop with stop_hook_active true' 0 s-count true reviewer-2
stop_s 'one block, then a green check clears the count' 2 s-reset false
printf '#!/bin/sh\necho green\n' >"$tmp/wt2/scripts/verify-fast.sh"
stop_s 'green check after a block' 0 s-reset false
printf '#!/bin/sh\nexit 1\n' >"$tmp/wt2/scripts/verify-fast.sh"
stop_s 'after green: 1st block again' 2 s-reset false
stop_s 'after green: 2nd block again' 2 s-reset false
stop_s 'after green: 3rd stop allowed' 0 s-reset false
check 'stop_hook_active as a string is not the flag' 2 stop-verify.sh \
  "{\"cwd\":\"$tmp/wt2\",\"session_id\":\"s-str\",\"stop_hook_active\":\"true\"}" TMPDIR="$tmp"

# --- verify-fast.sh: task 0181, clippy only on a host that can compile --------------------
mkdir "$tmp/darwin" "$tmp/linux"
printf '#!/bin/sh\necho Darwin\n' >"$tmp/darwin/uname"
printf '#!/bin/sh\necho Linux\n' >"$tmp/linux/uname"
chmod +x "$tmp/darwin/uname" "$tmp/linux/uname"
# vf_plan LABEL WANT_LINE UNAME_DIR [VAR=value ...]: a line of `verify-fast.sh --plan`
vf_plan() {
  label=$1 want=$2 bin=$3
  shift 3
  count=$((count + 1))
  plan=$(env PATH="$bin:$PATH" "$@" sh "$here/../../scripts/verify-fast.sh" --plan 2>&1)
  printf '%s\n' "$plan" | grep -qxF "$want" || { echo "FAIL (want line '$want'): verify-fast.sh --plan: $label"; fail=1; }
}
vf_plan 'Mac: no clippy, no cargo check' 'clippy: skip: this host cannot compile (not Linux)' "$tmp/darwin"
vf_plan 'Linux: clippy' 'clippy: run' "$tmp/linux"
vf_plan 'Mac, forced on' 'clippy: run' "$tmp/darwin" VERIFY_FAST_CLIPPY=1
vf_plan 'Linux, forced off' 'clippy: skip: VERIFY_FAST_CLIPPY=0' "$tmp/linux" VERIFY_FAST_CLIPPY=0
vf_plan 'the plan lists the hook tests' 'hooks' "$tmp/darwin"
# The plan does not show a probe outside clippy_mode, so read the script too.
count=$((count + 1))
if grep -Eq '^[[:space:]]*cargo check' "$here/../../scripts/verify-fast.sh"; then
  echo "FAIL: verify-fast.sh runs cargo check"; fail=1
fi

[ "$fail" = 0 ] && echo "guard tests: $count ok"
exit "$fail"
