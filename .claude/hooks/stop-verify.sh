#!/bin/sh
# Claude Code Stop and SubagentStop hook: a worker may not finish while the fast check is red.
# Claude Code blocks the end of a turn only on exit 2; most scripts exit 1 on failure, which would
# let the agent finish anyway. So any failure of the check becomes exit 2, with the last 30 lines.
# Runs only in a linked git worktree (a worker). The coordinator in the main checkout is not
# checked: Stop fires at the end of every turn. The check is `scripts/verify-fast.sh` (seconds,
# not the full CI); with no such file the hook allows. Claude Code limits repeated Stop blocks.
# Fails open: input it cannot read or parse, a missing python3 or git allows the stop, because a
# broken Stop hook must not trap the agent (guard.sh, for the dangerous commands, fails closed).
# Tests: .claude/hooks/guard.test.sh.
set -u
input=$(cat) || exit 0
dir=$(printf '%s' "$input" | python3 -I -c '
import json, sys
c = json.load(sys.stdin).get("cwd", "")
print(c.replace("\n", " ") if isinstance(c, str) else "")
' 2>/dev/null) || exit 0
[ -n "$dir" ] && [ -d "$dir" ] || dir=$(pwd)
git_dir=$(git -C "$dir" rev-parse --path-format=absolute --git-dir 2>/dev/null) || exit 0
common_dir=$(git -C "$dir" rev-parse --path-format=absolute --git-common-dir 2>/dev/null) || exit 0
[ "$git_dir" != "$common_dir" ] || exit 0 # main checkout: the coordinator, skip
root=$(git -C "$dir" rev-parse --show-toplevel 2>/dev/null) || exit 0
check=$root/scripts/verify-fast.sh
[ -f "$check" ] || exit 0
log=$(mktemp "${TMPDIR:-/tmp}/stop-verify.XXXXXX") || exit 0
if (cd "$root" && sh "$check") >"$log" 2>&1; then
  rm -f "$log"
  exit 0
fi
{
  echo "NOT DONE: scripts/verify-fast.sh failed. Fix it, then finish. Last lines (full log: $log):"
  tail -n 30 "$log"
} >&2
exit 2
