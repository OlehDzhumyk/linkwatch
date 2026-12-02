#!/bin/sh
# Claude Code Stop and SubagentStop hook: a worker may not finish while the fast check is red.
# Claude Code blocks the end of a turn only on exit 2; most scripts exit 1 on failure, which would
# let the agent finish anyway. So any failure of the check becomes exit 2, with the last 30 lines.
# Runs only in a linked git worktree (a worker). The coordinator in the main checkout is not
# checked: Stop fires at the end of every turn. The check is `scripts/verify-fast.sh` (seconds,
# not the full CI); with no such file the hook allows.
# The hook cannot trap an agent. Two bounds:
#   1. `stop_hook_active` true in the input (the agent already continued after a block): allow.
#   2. At most MAX_BLOCKS blocks in a row per session and agent (session_id + agent_id). The count
#      is a file in the worktree git dir, `stop-verify-<key>.blocks`; a green check deletes it,
#      and the stop after MAX_BLOCKS blocks is allowed (the file is deleted too). So a red base,
#      or a read-only reviewer in a red worktree, is held back twice and then released.
# Fails open: input it cannot read or parse, a missing python3 or git allows the stop, because a
# broken Stop hook must not trap the agent (guard.sh, for the dangerous commands, fails closed).
# Tests: .claude/hooks/guard.test.sh.
set -u
MAX_BLOCKS=2
input=$(cat) || exit 0
# Three lines: the working directory, "active" or "inactive" (stop_hook_active), the count key.
parsed=$(printf '%s' "$input" | python3 -I -c '
import json, re, sys
d = json.load(sys.stdin)
c = d.get("cwd", "")
print(c.replace("\n", " ") if isinstance(c, str) else "")
print("active" if d.get("stop_hook_active") is True else "inactive")
print(re.sub(r"[^A-Za-z0-9_-]", "_", "%s-%s" % (d.get("session_id", ""), d.get("agent_id", "")))[:80])
' 2>/dev/null) || exit 0
dir=$(printf '%s\n' "$parsed" | sed -n 1p)
[ "$(printf '%s\n' "$parsed" | sed -n 2p)" != active ] || exit 0
key=$(printf '%s\n' "$parsed" | sed -n 3p)
[ -n "$dir" ] && [ -d "$dir" ] || dir=$(pwd)
git_dir=$(git -C "$dir" rev-parse --path-format=absolute --git-dir 2>/dev/null) || exit 0
common_dir=$(git -C "$dir" rev-parse --path-format=absolute --git-common-dir 2>/dev/null) || exit 0
[ "$git_dir" != "$common_dir" ] || exit 0 # main checkout: the coordinator, skip
root=$(git -C "$dir" rev-parse --show-toplevel 2>/dev/null) || exit 0
check=$root/scripts/verify-fast.sh
[ -f "$check" ] || exit 0
state=$git_dir/stop-verify-$key.blocks
log=$(mktemp "${TMPDIR:-/tmp}/stop-verify.XXXXXX") || exit 0
if (cd "$root" && sh "$check") >"$log" 2>&1; then
  rm -f "$log" "$state"
  exit 0
fi
blocks=$(cat "$state" 2>/dev/null) || blocks=0
case $blocks in '' | *[!0-9]*) blocks=0 ;; esac
if [ "$blocks" -ge "$MAX_BLOCKS" ]; then
  rm -f "$state"
  echo "stop-verify: scripts/verify-fast.sh is still red after $MAX_BLOCKS blocks; allowing the stop (log: $log)." >&2
  exit 0
fi
echo $((blocks + 1)) >"$state" 2>/dev/null || exit 0 # cannot count: do not block
find "$git_dir" -maxdepth 1 -name 'stop-verify-*.blocks' -mtime +1 -exec rm -f {} + 2>/dev/null || true
{
  echo "NOT DONE: scripts/verify-fast.sh failed. Fix it, then finish. Last lines (full log: $log):"
  tail -n 30 "$log"
} >&2
exit 2
