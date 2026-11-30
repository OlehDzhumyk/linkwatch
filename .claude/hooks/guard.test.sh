#!/bin/sh
# Table tests for the Claude Code hooks in this folder: guard.sh (Bash), guard-edit.sh (Edit|Write),
# format-rs.sh and check-trailers.sh (PostToolUse). They feed sample hook JSON on stdin and compare the exit code.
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
bash_in() { check "$1" "$2" guard.sh "$(json Bash "$3" command "$1")" ${4:+"$4"}; }
edit_in() { check "$1" "$2" guard-edit.sh "$(json Edit "$3" file_path "$1")" ${4:+"$4"}; }

# --- guard.sh: blocked -------------------------------------------------------------------
bash_in 'ssh lab cargo build --release' 2 "$repo"
bash_in 'ssh -o BatchMode=yes lab "cd linkwatch && cargo test"' 2 "$repo"
bash_in 'ssh lab npm ci' 2 "$repo"
bash_in 'git push origin HEAD' 2 "$wt"
bash_in 'cd src && git push' 2 "$wt"
bash_in 'git -C /w/x push --force' 2 "$wt"
bash_in 'git -c push.default=current push' 2 "$wt"
bash_in "cd $wt && git push" 2 "$repo"
bash_in 'git commit -m x --no-verify' 2 "$repo"
bash_in 'git -C /x commit --no-verify -m x' 2 "$repo"
bash_in 'docker rm -f linkwatch-lab' 2 "$repo"
bash_in 'docker stop abc' 2 "$repo"
bash_in 'docker kill abc' 2 "$repo"
bash_in 'docker system prune -af' 2 "$repo"
bash_in 'docker volume rm lw-target-x' 2 "$repo"
bash_in 'cat .env' 2 "$repo"
bash_in 'grep KEY ./.env.local' 2 "$repo"
bash_in 'echo X=1 >> .env' 2 "$repo"
bash_in 'source "$HOME/app/.env"' 2 "$repo"
# --- guard.sh: allowed -------------------------------------------------------------------
bash_in 'cargo test --locked' 0 "$repo"
bash_in 'TARGET_VOLUME=lw-target-g1 scripts/ci.sh --docker' 0 "$wt"
bash_in 'ssh lab journalctl -u linkwatch --since today' 0 "$repo"
bash_in 'ssh lab systemctl status linkwatch' 0 "$repo"
bash_in 'git push origin master' 0 "$repo"
bash_in 'git status && git log --oneline' 0 "$wt"
bash_in 'git log --grep push' 0 "$wt"
bash_in 'echo "git is fine" && git add -A && git commit -m "fix the thing"' 0 "$wt"
bash_in 'docker ps && docker volume ls && docker run --rm img true' 0 "$repo"
bash_in '' 0 "$repo"
bash_in 'LINKWATCH_UPDATE_GOLDEN=1 cargo test' 0 "$repo"
bash_in 'cat .env.example' 0 "$repo"
bash_in "sed -i 's/only .env off-limits/x/' MEMORY.md" 0 "$repo"
bash_in "python3 - <<'EOF'
s = 'except .env files'
EOF" 0 "$repo"
bash_in 'git commit -qm "guard .env files"' 0 "$repo"
bash_in 'git commit -m x && cat .env' 2 "$repo"
bash_in 'cat ".env"' 2 "$repo"
bash_in 'cp .env.prod /tmp/x' 2 "$repo"
bash_in 'grep -rn process.env src/web/ui' 0 "$repo"
bash_in 'cargo build --features dotenv' 0 "$repo"
# --- guard.sh: fails closed --------------------------------------------------------------
check 'not JSON' 2 guard.sh 'this is not json'
check 'empty input' 2 guard.sh ''
check 'no tool_input' 2 guard.sh '{}'
check 'tool_input is null' 2 guard.sh '{"tool_input":null}'
check 'tool_input is a list' 2 guard.sh '{"tool_input":[]}'
check 'command is a number' 2 guard.sh '{"tool_input":{"command":5}}'
check 'cwd is a number' 2 guard.sh '{"cwd":5,"tool_input":{"command":"ls"}}'
check 'tool_input without command' 0 guard.sh '{"tool_input":{}}'
check 'no python3 or tools on PATH' 2 guard.sh '{"tool_input":{"command":"ls"}}' PATH=/nonexistent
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
fmt_in "$tmp/a.rs" "--edition 2024 $tmp/a.rs"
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
check 'not JSON' 0 check-trailers.sh 'this is not json'
check 'no python3 on PATH' 0 check-trailers.sh "$(json Bash "$g" command 'git commit')" PATH=/nonexistent

[ "$fail" = 0 ] && echo "guard tests: $count ok"
exit "$fail"
