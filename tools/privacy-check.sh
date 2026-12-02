#!/bin/sh
# Privacy check for this PUBLIC repository: personal or machine-specific strings.
#   tools/privacy-check.sh            every tracked file (CI)
#   tools/privacy-check.sh --staged   files staged for commit (pre-commit hook)
# Generic patterns are below. Your own words (user and host names, SSIDs, place names, the ISP,
# router models, real IPs) must never be committed: put them, one extended regex per line
# (case-insensitive, '#' comments), in the untracked file .git/info/privacy-patterns.
# Exit status: 0 clean, 1 findings.
set -u
cd "$(dirname "$0")/.." || exit 2
if [ "${1:-}" = "--staged" ]; then list='git diff --cached --name-only --diff-filter=ACMR'
elif git ls-files >/dev/null 2>&1; then list='git ls-files'
else
  # A copy without usable git data (a worktree copied into Docker): every file but build output.
  list='find . -type f -not -path ./target/* -not -path ./node_modules/* -not -path ./.git/* -not -path ./testdata/golden/local-* -not -path ./.idea/*'
fi
patterns=$(mktemp); trap 'rm -f "$patterns"' EXIT
cat > "$patterns" <<'P'
/Users/[A-Za-z0-9._-]+
/home/[a-z][a-z0-9_-]*/
[A-Za-z0-9._%+-]+@(gmail|yahoo|outlook|hotmail|icloud|proton|ukr)\.[a-z]+
P
own="$(git rev-parse --git-path info/privacy-patterns 2>/dev/null || echo /nonexistent)"
[ -f "$own" ] && grep -Ev '^[[:space:]]*(#|$)' "$own" >> "$patterns"
# Allowed: placeholders in docs and tests.
allow='/home/user/|/home/alice/|/home/linkwatch/|/Users/you|/Users/name'
set -f  # the find patterns in $list are not paths on disk: a glob that matched made find fail and the check pass without a scan
found=$($list | sed 's#^\./##' | grep -Ev '^(src/web/ui/dist/|Cargo.lock$|tools/privacy-check.sh$)' | while IFS= read -r f; do
  [ -f "$f" ] && grep -IinEH -f "$patterns" "$f" | grep -Eiv "$allow"
done)
if [ -n "$found" ]; then
  printf '%s\n' "$found" | cut -c1-200
  echo "privacy-check: personal or machine-specific strings found (see AGENTS.md, Ways to hurt yourself)."
  exit 1
fi
echo "privacy-check: clean"
