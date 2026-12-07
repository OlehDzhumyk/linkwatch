#!/usr/bin/env bash
# End-of-wave check: is HANDOFF complete enough for a new coordinator session?
# Copied from the agent-workflows canon (task 0368). linkwatch change: the size check counts
# every line (coordinator.md rule 9: HANDOFF.md at most 80 lines; numbers come from scripts).
# Usage: bash .claude/skills/coordinate/handoff-check.sh [file]   (run from the main checkout;
#        default file: HANDOFF.md, tasks/HANDOFF.md or HANDOVER.md, the first that exists)
# Env:   BASE (default HEAD) - unmerged agent branches are measured against it
#        HANDOFF_MAX_LINES (default 80) - lines in the file
#        HANDOFF_MAX_OWNER (default 3), HANDOFF_MAX_PENDING (default 3), INTEGRATION_MAX_DAYS (default 2)
#        - WARN limits: open items in "Needs owner", "review pending:" lines, age of the oldest
#        commit on the current branch that is not on its remote branch
# Optional line in the file: <!-- handoff-check: sections=In flight|Next|Needs owner -->
# Exit 0: all checks pass. Exit 1: a check failed (each failure printed on one line).
# WARN lines do not change the exit code: nobody measured those limits, and a false stop costs more.
[ -n "${BASH_VERSION:-}" ] || exec bash "$0" "$@"
set -uo pipefail

f=${1:-}
if [[ -z "$f" ]]; then
  for c in HANDOFF.md tasks/HANDOFF.md HANDOVER.md; do [[ -f "$c" ]] && { f=$c; break; }; done
fi
[[ -n "$f" && -f "$f" ]] || { echo "FAIL no HANDOFF file (give a path)"; exit 1; }

bad=0; n=0
fail() { echo "FAIL $*"; bad=1; }
ok() { n=$((n+1)); }
warn() { echo "WARN $*"; }

# 1. Written today.
today=$(date +%F)
if grep -q "$today" <<<"$(head -n 8 "$f")"; then ok; else fail "no date $today in the first 8 lines (write 'Updated: $today ...')"; fi

# 2. No template placeholders left (the ones in templates/HANDOFF.md).
ph='YYYY-MM-DD|<(sha|task id|thread id|decision|date|n|green/red|\.\.\.)>|<(coordinator|model|tag or|PR watches)[ ,|]'
if grep -nE "$ph" "$f" >/dev/null; then
  fail "template placeholders left: $(grep -nE "$ph" "$f" | head -3 | tr '\n' ' ')"
else ok; fi

# 3. Required sections (case-insensitive substring match).
sections=$(sed -n 's/.*<!-- handoff-check: sections=\(.*\) -->.*/\1/p' "$f" | head -1)
[[ -n "$sections" ]] || sections='In flight|Next|Needs owner'
IFS='|' read -r -a want <<<"$sections"
for s in "${want[@]}"; do
  if grep -qiF -- "$s" "$f"; then ok; else fail "no section '$s'"; fi
done

# 4. Size: every line counts.
max=${HANDOFF_MAX_LINES:-80}
lines=$(awk 'END {print NR}' "$f")
if (( lines <= max )); then ok; else fail "$lines lines (limit $max): move history to task files or git"; fi

# 5. No worker left running (a cell that says exactly 'running' or 'in-progress').
if grep -niE '\|[[:space:]]*(running|in[- ]progress)[[:space:]]*\|' "$f" >/dev/null; then
  fail "a worker is 'running' or 'in-progress': wait for its report or cancel it; if the owner agreed, write 'running, owner agreed'"
else ok; fi

# 6-7. Git: every unmerged agent branch is named; the file is committed.
if git rev-parse --git-dir >/dev/null 2>&1; then
  base=${BASE:-HEAD}
  main_wt=$(git worktree list --porcelain | sed -n '1s/^worktree //p')
  branches=$( { git worktree list --porcelain | awk -v m="$main_wt" '/^worktree /{w=$2} /^branch /{if (w!=m) print $2}' | sed 's#^refs/heads/##'
                git for-each-ref --format='%(refname:short)' 'refs/heads/agent/*' 'refs/heads/t3/*' 'refs/heads/worktree-*'; } | sort -u)
  for b in $branches; do
    git merge-base --is-ancestor "$b" "$base" 2>/dev/null && continue
    if grep -qF -- "$b" "$f"; then ok; else fail "unmerged branch '$b' is not named in $f"; fi
  done
  if ! st=$(git status --porcelain -- "$f" 2>&1); then fail "git status failed for $f (outside this repo?): $st"
  elif [[ -z "$st" ]]; then ok; else fail "$f has uncommitted changes: commit it"; fi
  # Integration age (WARN): the oldest commit on this branch that its remote branch does not have.
  cur=$(git branch --show-current)
  up=$(git for-each-ref --format='%(upstream:short)' "refs/heads/$cur" 2>/dev/null)
  [[ -n "$up" ]] || { git rev-parse -q --verify "refs/remotes/origin/$cur" >/dev/null && up=origin/$cur; }
  if [[ -z "$cur" ]]; then :
  elif [[ -z "$up" ]]; then
    warn "no remote branch for '$cur': integration age unknown; the work lives on one disk"
  else
    oldest=$(git log --format=%ct "$up..$cur" | tail -n 1)
    maxd=${INTEGRATION_MAX_DAYS:-2}
    if [[ -n "$oldest" ]]; then
      age=$(( ($(date +%s) - oldest) / 86400 ))
      (( age <= maxd )) || warn "integration age: a commit on '$cur' is $age days old and not on $up (limit $maxd): make it item 1 of Next"
    fi
  fi
else
  echo "SKIP git checks: not a git repository"
fi

# 8. WIP limits (WARN).
items() {   # open list items of the section whose heading contains $1 ("none" lines do not count)
  awk -v h="$1" 'BEGIN { h = tolower(h) }
    /^#+ / { on = index(tolower($0), h) > 0; next }
    on && /^[[:space:]]*([-*]|[0-9]+\.) / && tolower($0) !~ /(^|[^a-z])none([^a-z]|$)/ { c++ }
    END { print c + 0 }' "$f"
}
owner=$(items "needs owner"); max_o=${HANDOFF_MAX_OWNER:-3}
(( owner <= max_o )) || warn "$owner open items in 'Needs owner' (limit $max_o): ask the owner before new tasks that add more"
pending=$(grep -iE 'review pending:' "$f" | grep -viE 'review pending: *none' | grep -c . || true)
max_p=${HANDOFF_MAX_PENDING:-3}
(( pending <= max_p )) || warn "$pending 'review pending:' lines (limit $max_p): no new risky tasks until the named model reviews them"

(( bad == 0 )) && echo "OK handoff-check: $n checks passed ($f)"
exit $bad
