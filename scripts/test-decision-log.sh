#!/usr/bin/env bash
# Tests for scripts/log-decision.sh (canon test, task 0368). Run from any directory:
#   sh scripts/test-decision-log.sh
[ -n "${BASH_VERSION:-}" ] || exec bash "$0" "$@"
set -uo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
script=$root/scripts/log-decision.sh
[[ -f "$script" ]] || { echo "missing: $script"; exit 1; }

tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
export DECISION_LOG=$tmp/.audit/decisions.tsv
bad=0; count=0
fail() { echo "FAIL $1"; bad=1; }
expect() { # expect <exit> <name> [args...]
  local want=$1 name=$2; shift 2
  local got; got=$(bash "$script" "$@" >"$tmp/out" 2>&1; echo $?)
  count=$((count+1))
  [[ "$got" == "$want" ]] || { fail "$name: want exit $want got $got"; cat "$tmp/out"; }
}
row() { sed -n "$(( $1 + 1 ))p" "$DECISION_LOG"; }     # row <id>
cell() { row "$1" | cut -f "$2"; }                      # cell <id> <column number>
check() { count=$((count+1)); [[ "$2" == "$3" ]] || fail "$1: want [$3] got [$2]"; }

expect 0 "first row" 0001 "use SQLite" "SQLite|Postgres" "one user, no server" "commit abc123"
check "header" "$(head -n 1 "$DECISION_LOG")" $'id\ttime\ttask\tdecision\toptions\treason\tevidence\tsupersedes'
check "first id" "$(cell 1 1)" "1"
check "time format" "$(cell 1 2 | grep -cE '^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}Z$')" "1"

expect 0 "tab and leading = in reason" 0001 "keep timeout" "30s|60s" $'=SUM(A1)\tsecond part' "log.txt:12"
check "tab row has 8 cells" "$(row 2 | awk -F'\t' '{print NF}')" "8"
check "tab escaped, = prefixed" "$(cell 2 6)" "'=SUM(A1)\\tsecond part"

expect 0 "newline in decision" 0002 $'line one\nline two' "-" "+1 from review" "@owner said so"
check "log still has 3 rows" "$(( $(wc -l <"$DECISION_LOG") - 1 ))" "3"
check "newline escaped" "$(cell 3 4)" 'line one\nline two'
check "- prefixed" "$(cell 3 5)" "'-"
check "+ prefixed" "$(cell 3 6)" "'+1 from review"
check "@ prefixed" "$(cell 3 7)" "'@owner said so"

expect 0 "backslash kept reversible" 0002 'path C:\tmp' "a" "b" "c"
check "backslash doubled" "$(cell 4 4)" 'path C:\\tmp'

expect 0 "supersedes existing row" --supersedes 1 0001 "use Postgres" "SQLite|Postgres" "two users after all" "issue 7"
check "supersedes column" "$(cell 5 8)" "1"
check "old row unchanged" "$(cell 1 4)" "use SQLite"

expect 2 "supersedes unknown row" --supersedes 99 0001 "x" "y" "z" "e"
expect 2 "supersedes not a number" --supersedes abc 0001 "x" "y" "z" "e"
expect 2 "too few arguments" 0001 "x" "y"
expect 2 "empty decision" 0001 "" "y" "z" "e"
check "failed calls add no row" "$(( $(wc -l <"$DECISION_LOG") - 1 ))" "5"
check "lock released" "$( [[ -e "$DECISION_LOG.lock" ]] && echo held || echo free)" "free"

printf 'other\theader\n' >"$tmp/other.tsv"
DECISION_LOG=$tmp/other.tsv expect 2 "file with another header" 0001 "x" "y" "z" "e"

[[ $bad -eq 0 ]] && echo "OK: $count decision-log cases" || { echo "decision-log tests FAILED"; exit 1; }
