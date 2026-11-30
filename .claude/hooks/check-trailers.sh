#!/bin/sh
# Claude Code PostToolUse hook for Bash: after a `git commit` or `git merge`, run
# tools/check-trailers.py on the branch range (merge-base with origin/master, else master), the
# same range scripts/ci.sh checks. A missing Golden-change/Baseline-change trailer then shows up
# at once, not minutes later in Docker CI. Exit 2 shows the finding to the agent (the commit is
# already made: fix it with `git commit --amend` or a new commit). Never blocks on its own
# errors: unreadable input, no python3 or no git range exits 0. Tests: guard.test.sh.
set -u
parsed=$(cat | python3 -I -c '
import json, sys
d = json.load(sys.stdin)
c = d["tool_input"].get("command", "")
w = d.get("cwd", "")
print(w if isinstance(w, str) else "")
print(c if isinstance(c, str) else "")
' 2>/dev/null) || exit 0
cwd=$(printf '%s\n' "$parsed" | sed -n 1p)
cmd=$(printf '%s\n' "$parsed" | sed 1d)
printf '%s' "$cmd" | grep -Eq '(^|[;&|(`])[[:space:]]*git([[:space:]]+-C[[:space:]]+[^[:space:]]+)*[[:space:]]+(commit|merge)([[:space:]]|$)' || exit 0
# `git -C <dir>` names the repository; else the session directory.
dir=$(printf '%s' "$cmd" | sed -nE 's/.*git[[:space:]]+-C[[:space:]]+([^[:space:]]+)[[:space:]]+(commit|merge).*/\1/p' | tail -n 1)
[ -n "$dir" ] || dir=${cwd:-.}
cd "$dir" 2>/dev/null || exit 0
top=$(git rev-parse --show-toplevel 2>/dev/null) || exit 0
[ -f "$top/tools/check-trailers.py" ] || exit 0
base=
for ref in origin/master master; do
  base=$(git merge-base "$ref" HEAD 2>/dev/null) && break
done
[ -n "$base" ] || exit 0
[ "$base" != "$(git rev-parse HEAD)" ] || exit 0
out=$(cd "$top" && python3 tools/check-trailers.py "$base..HEAD" 2>&1) && exit 0
printf 'check-trailers.sh: the branch fails tools/check-trailers.py (CI gate):\n%s\n' "$out" | tail -n 20 >&2
exit 2
