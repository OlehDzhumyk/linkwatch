#!/usr/bin/env bash
# Tests for .claude/skills/coordinate/handoff-check.sh (canon test, task 0368). Run from any
# directory: sh scripts/test-handoff-check.sh
[ -n "${BASH_VERSION:-}" ] || exec bash "$0" "$@"
set -uo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
check=$root/.claude/skills/coordinate/handoff-check.sh
[[ -f "$check" ]] || { echo "missing: $check"; exit 1; }

tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
repo=$tmp/repo
git init -q -b main "$repo"
g() { git -C "$repo" -c user.email=t@t -c user.name=t "$@"; }
today=$(date +%F)
good="# HANDOFF
Updated: $today 18:00 by coordinator
## In flight
none
## Next
1. 0002
## Needs owner
- none"
printf '%s\n' "$good" >"$repo/HANDOFF.md"; g add HANDOFF.md; g commit -qm init

bad=0; count=0
expect() { # expect <exit> <name> [args...]
  local want=$1 name=$2; shift 2
  local got; got=$( (cd "$repo" && bash "$check" "$@") >"$tmp/out" 2>&1; echo $?)
  count=$((count+1))
  [[ "$got" == "$want" ]] || { echo "FAIL $name: want $want got $got"; cat "$tmp/out"; bad=1; }
}
put() { printf '%s\n' "$1" >"$repo/HANDOFF.md"; g add HANDOFF.md; g commit -qm edit; }

expect 0 "complete handoff passes"
put "${good/$today/2020-01-01}";                         expect 1 "old date fails"
put "$good"$'\n'"- YYYY-MM-DD placeholder";              expect 1 "placeholder fails"
put "${good/Needs owner/Questions}";                     expect 1 "missing section fails"
put "${good/Needs owner/Рішення}"$'\n'"<!-- handoff-check: sections=In flight|Next|Рішення -->"
expect 0 "sections from the file"
put "$good"$'\n'"| 0001 | agent/0001 | running | merge |"; expect 1 "running worker fails"
put "$good"$'\n'"| 0001 | agent/0001 | running, owner agreed | merge |"; expect 0 "running with owner consent passes"
put "$good"$'\n'"| 0001 | agent/0001 | in-progress | merge |"; expect 1 "in-progress worker fails"
put "$good"$'\n'"| 0001 | agent/0001 | t3-1 | done | merge |"; expect 0 "done worker passes"
put "$good"$'\n'"| 0001 | agent/0001 | <thread id> | done | merge |"; expect 1 "thread id placeholder fails"
put "$good"$'\n'"- Merged: <n>";                         expect 1 "count placeholder fails"
put "$good"$'\n'"- Review pending: <model, after date | none>"; expect 1 "model placeholder fails"
put "$good"$'\n'"- Vec<T> in <code>docs</code>";        expect 0 "code with angle brackets passes"
put "$good"; printf 'x\n' >>"$repo/HANDOFF.md";          expect 1 "uncommitted handoff fails"
g checkout -q HANDOFF.md
put "$good"$'\n'"$(for i in $(seq 1 80); do echo "- line $i"; done)"; expect 1 "too long fails"
put "$good"$'\n'"$(for i in $(seq 1 72); do echo "- line $i"; done)"; expect 0 "80 lines pass"
put "$good"$'\n'"## Counts"$'\n'"$(for i in $(seq 1 80); do echo "- line $i"; done)"; expect 1 "a Counts heading does not hide lines"
put "$good"
g branch agent/0007; g checkout -q agent/0007; g commit -q --allow-empty -m work; g checkout -q main
expect 1 "unmerged branch not named fails"
put "$good"$'\n'"- agent/0007: review"; expect 0 "unmerged branch named passes"
put "$good"; g merge -q --no-ff -m merge agent/0007;    expect 0 "merged branch need not be named"


# WARN checks: exit stays 0; the output has (or has not) the WARN text.
warns() { # warns <name> <yes|no> <text>
  count=$((count+1))
  if [[ $2 == yes ]]; then grep -qF "WARN $3" "$tmp/out"; else ! grep -qF "WARN $3" "$tmp/out"; fi ||
    { echo "FAIL $1: WARN '$3' want $2:"; sed 's/^/  /' "$tmp/out"; bad=1; }
}
owners=$'\n- a\n- b\n- c'
put "${good/- none/$owners}";                             expect 0 "3 owner items pass"
warns "3 owner items" no "3 open items"
put "${good/- none/$owners$'\n'- d}";                    expect 0 "4 owner items still pass"
warns "4 owner items" yes "4 open items in 'Needs owner'"
p4=$'\n- review pending: 0001 neon, after 12-08\n- review pending: 0002 neon\n- review pending: 0003 neon\n- review pending: 0004 neon'
put "$good$p4";                                           expect 0 "4 review pending lines still pass"
warns "4 review pending" yes "4 'review pending:' lines"
put "$good"$'\n- review pending: none';                   expect 0 "review pending none passes"
warns "review pending none" no "'review pending:' lines"
warns "no remote" yes "no remote branch for 'main'"
git init -q --bare "$tmp/remote.git"; g remote add origin "$tmp/remote.git"; g push -q -u origin main 2>/dev/null
expect 0 "pushed branch passes";                          warns "pushed branch" no "integration age"
warns "remote exists" no "no remote branch"
printf 'x\n' >"$repo/old.txt"; g add old.txt
GIT_COMMITTER_DATE="$(( $(date +%s) - 4*86400 )) +0000" g commit -qm old
expect 0 "old unpushed commit still passes";              warns "old unpushed commit" yes "integration age: a commit on 'main' is 4 days old"
INTEGRATION_MAX_DAYS=5 expect 0 "limit from env"
warns "limit from env" no "integration age"

outside=$tmp/outside; mkdir -p "$outside"; printf '%s\n' "$good" >"$outside/HANDOFF.md"
expect 1 "file outside the repo fails" "$outside/HANDOFF.md"

(( bad == 0 )) && echo "OK: $count handoff-check cases"
exit $bad
