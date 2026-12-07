#!/usr/bin/env bash
# Append one row to the decision log of an unattended run (skill: .claude/skills/decision-log).
#   scripts/log-decision.sh [--supersedes <id>] <task> <decision> <options> <reason> <evidence>
# Log file: $DECISION_LOG, default .audit/decisions.tsv (gitignored). Prints the new row id.
# Append-only: never edit a row. A wrong row gets a new row with --supersedes <its id>.
# Each cell stays on one line: \ -> \\, tab -> \t, newline -> \n, CR -> \r.
# A cell that starts with = + - @ gets a leading ' so a spreadsheet does not run it as a formula.
# Exit 2 on bad usage, an unknown --supersedes id or a log file with another header.
[ -n "${BASH_VERSION:-}" ] || exec bash "$0" "$@"
set -uo pipefail

log=${DECISION_LOG:-.audit/decisions.tsv}
header=$'id\ttime\ttask\tdecision\toptions\treason\tevidence\tsupersedes'
usage() { echo "usage: log-decision.sh [--supersedes <id>] <task> <decision> <options> <reason> <evidence>" >&2; exit 2; }

supersedes=""
if [[ "${1:-}" == "--supersedes" ]]; then
  [[ $# -ge 2 ]] || usage
  supersedes=$2; shift 2
  [[ "$supersedes" =~ ^[1-9][0-9]*$ ]] || { echo "log-decision: --supersedes needs a row id, got '$supersedes'" >&2; exit 2; }
fi
[[ $# -eq 5 ]] || usage
[[ -n "$1" && -n "$2" ]] || { echo "log-decision: task and decision must not be empty" >&2; exit 2; }

esc() {
  local v=$1
  v=${v//\\/\\\\}; v=${v//$'\t'/\\t}; v=${v//$'\n'/\\n}; v=${v//$'\r'/\\r}
  case "$v" in [=+@-]*) v="'$v" ;; esac
  printf '%s' "$v"
}

mkdir -p "$(dirname "$log")" || exit 1
lock="$log.lock"; tries=0
until mkdir "$lock" 2>/dev/null; do
  tries=$((tries+1)); [[ $tries -lt 50 ]] || { echo "log-decision: $lock is held; remove it if no run is active" >&2; exit 1; }
  sleep 0.1
done
trap 'rmdir "$lock" 2>/dev/null' EXIT

if [[ -s "$log" ]]; then
  first=$(head -n 1 "$log")
  [[ "$first" == "$header" ]] || { echo "log-decision: $log has another header; not a decision log" >&2; exit 2; }
else
  printf '%s\n' "$header" >"$log"
fi

last=$(( $(wc -l <"$log") - 1 ))
if [[ -n "$supersedes" ]] && (( supersedes > last )); then
  echo "log-decision: no row $supersedes in $log (last id: $last)" >&2; exit 2
fi
id=$((last + 1))
row="$id"$'\t'"$(date -u +%Y-%m-%dT%H:%M:%SZ)"
for cell in "$1" "$2" "$3" "$4" "$5"; do row+=$'\t'"$(esc "$cell")"; done
row+=$'\t'"$supersedes"
printf '%s\n' "$row" >>"$log"
echo "$id"
