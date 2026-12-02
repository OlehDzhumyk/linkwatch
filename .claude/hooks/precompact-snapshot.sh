#!/bin/sh
# Claude Code PreCompact hook (auto and manual): before the context is compacted, write a git
# snapshot (last commits, status, worktrees) to <git common dir>/handoff-snapshot.md, so the
# coordinator can see after a compaction what HANDOFF.md does not have yet. The file is outside
# the tree: no dirty HANDOFF.md stops merge.sh. The last 5 snapshots are kept, newest first.
# Never blocks the compaction: always exit 0 (exit 2 would block it). Tests: guard.test.sh.
set -u
cwd=$(cat | python3 -I -c '
import json, sys
d = json.load(sys.stdin)
w = d.get("cwd", "")
print(w if isinstance(w, str) else "")
' 2>/dev/null) || cwd=
[ -n "$cwd" ] || cwd=$(pwd)
cd "$cwd" 2>/dev/null || exit 0
common=$(git rev-parse --path-format=absolute --git-common-dir 2>/dev/null) || exit 0
out="$common/handoff-snapshot.md"
new=$(mktemp "$common/handoff-snapshot.XXXXXX") || exit 0
{
  printf '## Snapshot %s (before compaction)\n\n' "$(date -u '+%Y-%m-%d %H:%M UTC')"
  printf 'Directory: %s, branch %s\n\n```\n' "$(basename "$(git rev-parse --show-toplevel 2>/dev/null)")" "$(git branch --show-current 2>/dev/null)"
  git log --oneline -5 2>/dev/null
  printf -- '--- status\n'
  git status --short 2>/dev/null | head -n 30
  printf -- '--- worktrees\n'
  git worktree list 2>/dev/null
  printf '```\n\n'
  # Keep the 4 older snapshots.
  [ -f "$out" ] && awk '/^## Snapshot /{n++} n<=4' "$out"
} >"$new" 2>/dev/null
mv -f "$new" "$out" 2>/dev/null || rm -f "$new"
exit 0
