#!/bin/sh
# Tests of the compare step of scripts/verify-linkwatch.sh: sh scripts/verify-linkwatch.test.sh
# Small evidence folders stand for a run: no Docker, no build. The last part reads the real
# testdata/verify-linkwatch/expect.tsv, so a bad row there fails this test.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
tmp=$(mktemp -d "${TMPDIR:-/tmp}/verify-linkwatch-test.XXXXXX")
trap 'rm -rf "$tmp"' EXIT
failed=0

expect() { # name, expected exit, text that the output must hold...
  name=$1 want=$2
  shift 2
  for text in "$@"; do
    if [ "$rc" != "$want" ] || ! printf '%s\n' "$out" | grep -qF -- "$text"; then
      printf 'FAIL: %s (exit %s, want %s, and the text: %s)\n%s\n' "$name" "$rc" "$want" "$text" "$out"
      failed=1
      return 0
    fi
  done
  printf 'ok: %s\n' "$name"
}
refuse() { # name, text that the output must not hold
  if printf '%s\n' "$out" | grep -qF -- "$2"; then
    printf 'FAIL: %s (the output holds: %s)\n%s\n' "$1" "$2" "$out"
    failed=1
  fi
}
run() { rc=0; out=$(sh "$here/verify-linkwatch.sh" --compare "$@" 2>&1) || rc=$?; }

# One evidence folder that matches the rows below. A case changes one file in a copy of it.
good=$tmp/good
mkdir "$good"
cat >"$good/report.json" <<'EOF'
{"verdict": "single_path", "verdict_code": "single_health_no_wifi",
 "verdict_args": {"iface": "dummy0", "longest": "41", "n": "1"},
 "verdict_summary": "Path dummy0 was down 41 s (1 incident(s)).",
 "network_incidents": 1, "episodes": [{"state": "wan_down"}], "ok": true, "gone": null}
EOF
cat >"$good/status.json" <<'EOF'
{"ifaces": {"dummy0": {"state": "wan_down"}, "wlan0": {"state": "link_down"}}}
EOF
cp "$good/report.json" "$good/analyze.json"
printf '# linkwatch report\n\nPeriod: x\n\nPath dummy0 was down 41 s (1 incident(s)).\n' >"$good/analyze.md"
rows=$tmp/expect.tsv
cat >"$rows" <<'EOF'
# a comment and an empty line are not rows

status.json	ifaces.dummy0.state	"wan_down"
status.json	ifaces.wlan0.state	"link_down"
report.json	verdict	"single_path"
report.json	verdict_args.n	"1"
report.json	network_incidents	1
report.json	episodes.0.state	"wan_down"
report.json	ok	true
report.json	gone	null
report.json	verdict_summary	text:Path {iface} was down {longest} s ({n} incident(s)).
analyze.md	line:1	"# linkwatch report"
analyze.md	line:5	text:Path {iface} was down {longest} s ({n} incident(s)).
EOF
case_dir() { rm -rf "$tmp/case" && cp -R "$good" "$tmp/case"; } # a fresh copy of the good folder
edit() { # file, python expression over the text `t`: write its value back
  python3 -I -c 'import sys; p = sys.argv[1]; t = open(p).read(); open(p, "w").write(eval(sys.argv[2]))' "$tmp/case/$1" "$2"
}

run "$rows" "$good"
expect "all values equal" 0 "compare: 11 values, 0 wrong"
refuse "all values equal: no FAIL line" "FAIL"

case_dir
edit report.json 't.replace("Path dummy0 was down", "Path dummy0 was off")'
run "$rows" "$tmp/case"
expect "a changed headline fails and is named" 1 'FAIL report.json verdict_summary: want "Path dummy0 was down 41 s' \
  'got "Path dummy0 was off 41 s' "compare: 11 values, 1 wrong"

case_dir
edit report.json 't.replace("\"n\": \"1\"", "\"n\": \"2\"")'
run "$rows" "$tmp/case"
expect "a changed argument fails its row and the filled headline" 1 'FAIL report.json verdict_args.n: want "1", got "2"' \
  "FAIL report.json verdict_summary" "compare: 11 values, 2 wrong"

case_dir
edit report.json 't.replace("single_path", "line_problem")'
run "$rows" "$tmp/case"
expect "a changed verdict fails" 1 'FAIL report.json verdict: want "single_path", got "line_problem"'

case_dir
edit status.json 't.replace("link_down", "ok")'
run "$rows" "$tmp/case"
expect "a changed live state fails" 1 'FAIL status.json ifaces.wlan0.state: want "link_down", got "ok"'

case_dir
edit report.json 't.replace("\"network_incidents\": 1", "\"network_incidents\": \"1\"")'
run "$rows" "$tmp/case"
expect "a number is not its text" 1 'FAIL report.json network_incidents: want 1, got "1"'

case_dir
edit report.json 't.replace("\"ok\": true", "\"ok\": 1")'
run "$rows" "$tmp/case"
expect "true is not 1" 1 "FAIL report.json ok: want true, got 1"

case_dir
edit report.json 't.replace("\"gone\": null", "\"other\": null")'
run "$rows" "$tmp/case"
expect "a missing key is not null" 1 "FAIL report.json gone: missing, want null"

case_dir
edit report.json 't.replace("[{\"state\": \"wan_down\"}]", "[]")'
run "$rows" "$tmp/case"
expect "a missing list item fails" 1 "FAIL report.json episodes.0.state: missing"

case_dir
edit analyze.md 't.replace("was down", "was up")'
run "$rows" "$tmp/case"
expect "a changed Markdown headline fails" 1 'FAIL analyze.md line:5: want "Path dummy0 was down 41 s'

case_dir
printf '# linkwatch report\n' >"$tmp/case/analyze.md"
run "$rows" "$tmp/case"
expect "a short Markdown file fails" 1 "FAIL analyze.md line:5: missing"

case_dir
edit analyze.json 't.replace("\"longest\": \"41\", ", "")'
run "$rows" "$tmp/case"
expect "the Markdown headline takes its arguments from analyze.json" 1 "FAIL analyze.md line:5: analyze.json has no verdict_args.longest"

case_dir
rm "$tmp/case/status.json"
run "$rows" "$tmp/case"
expect "a missing evidence file fails every row of it" 1 "FAIL status.json: cannot read" "compare: 11 values, 2 wrong"

case_dir
printf '{"verdict": ' >"$tmp/case/report.json"
run "$rows" "$tmp/case"
expect "a broken JSON file fails" 1 "FAIL report.json: cannot read"

printf 'report.json\tverdict\n' >"$tmp/bad.tsv"
run "$tmp/bad.tsv" "$good"
expect "a row without a value cannot run" 2 "bad row 1"
printf 'report.json\tverdict\tsingle_path\n' >"$tmp/bad.tsv"
run "$tmp/bad.tsv" "$good"
expect "a value that is not JSON cannot run" 2 "bad row 1" "not JSON"
printf '# only a comment\n' >"$tmp/bad.tsv"
run "$tmp/bad.tsv" "$good"
expect "a file without rows cannot run" 2 "no rows"

# The real expected values: every row parses (exit 1, not 2) and names a file of a run.
mkdir "$tmp/empty"
run "$here/../testdata/verify-linkwatch/expect.tsv" "$tmp/empty"
expect "expect.tsv: every row is valid" 1 "FAIL status.json: cannot read" "FAIL report.json: cannot read" \
  "FAIL analyze.json: cannot read" "FAIL analyze.md: cannot read"
other=$(printf '%s\n' "$out" | grep '^FAIL' | grep -vE '^FAIL (status|report|analyze)\.(json|md): cannot read' || true)
[ -z "$other" ] || { printf 'FAIL: expect.tsv names another file:\n%s\n' "$other"; failed=1; }

[ "$failed" = 0 ] && echo "verify-linkwatch tests: all passed"
exit "$failed"
