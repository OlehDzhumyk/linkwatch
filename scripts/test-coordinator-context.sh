#!/usr/bin/env bash
# Test of .claude/hooks/coordinator-context.py. Run: bash scripts/test-coordinator-context.sh
set -uo pipefail
root=$(cd "$(dirname "$0")/.." && pwd); hook=$root/.claude/hooks/coordinator-context.py
[[ -f "$hook" ]] || { echo "missing hook: $hook"; exit 1; }
w=$(mktemp -d); trap 'rm -rf "$w"' EXIT; export TMPDIR=$w COORD_REPEAT_SEC=0; bad=0; n=0
row() { # tokens, tool name
  printf '{"type":"assistant","message":{"usage":{"input_tokens":2,"cache_read_input_tokens":%s},"content":[{"type":"tool_use","name":"%s"}]}}\n' "$1" "$2"; }
call() { # session, bytes, file path, agent id
  python3 - "$w" "$@" <<'PY' | python3 "$hook"
import json, sys
w, s, n, path, agent = sys.argv[1:]
d = dict(session_id=s, transcript_path=f"{w}/{s}.jsonl", tool_input=dict(file_path=path), tool_response=dict(file=dict(content="x" * int(n))))
if agent: d["agent_id"] = agent
print(json.dumps(d))
PY
}
check() { # name, wanted text or "" for silence, output
  n=$((n+1)); if [[ -z "$2" && -z "$3" ]] || [[ -n "$2" && "$3" == *"$2"* ]]; then echo "ok $1"; else echo "FAIL $1: $3"; bad=1; fi; }

{ row 1000 Agent; row 1000 Agent; } >"$w/worker.jsonl"
check "a worker gets nothing" "" "$(call worker 12000 /a.rs "")"
{ row 1000 Agent; row 1000 mcp__t3-code__delegate_task; row 1000 Agent; } >"$w/c.jsonl"
check "a long read" "12 kB" "$(call c 12000 /a.rs "")"
check "a short read" "" "$(call c 9000 /a.rs "")"
check "its own file" "" "$(call c 12000 /p/tasks/0001-x.md "")"
check "a subagent of the coordinator" "" "$(call c 12000 /a.rs a1)"
row 210000 Read >>"$w/c.jsonl"; check "a full context" "210k" "$(call c 10 /a.rs "")"
row 230000 Read >>"$w/c.jsonl"; check "no repeat" "" "$(call c 10 /a.rs "")"
row 261000 Read >>"$w/c.jsonl"; check "a repeat after 50k" "261k" "$(call c 10 /a.rs "")"
row 60000 Read >>"$w/c.jsonl"; check "silence after a compaction" "" "$(call c 10 /a.rs "")"
row 205000 Read >>"$w/c.jsonl"; check "a warning in the next round" "205k" "$(call c 10 /a.rs "")"
raw() { # kind of the tool response
  python3 - "$w" "$1" <<'PY' | python3 "$hook"
import json, sys
big = "x" * 12000
r = dict(bash=dict(stdout=big, stderr=""), hidden=dict(stdout="a", bashEditDiff=big), picture=dict(type="image", file=dict(base64=big)),
         pdf=dict(type="pdf", file=dict(base64=big)), saved=dict(stdout=big, persistedOutputPath="/x"), own=dict(stdout=big), mixed=dict(stdout=big), err=dict(stdout="", stderr=big))
command = dict(own="cd /p && cat tasks/0001-x.md HANDOFF.md", mixed="git show HEAD | cat; cat tasks/1.md").get(sys.argv[2], "x")
print(json.dumps(dict(session_id="c", transcript_path=sys.argv[1] + "/c.jsonl", tool_input=dict(command=command), tool_response=r[sys.argv[2]])))
PY
}
check "long Bash output" "12 kB" "$(raw bash)"
check "Bash fields that the model does not see" "" "$(raw hidden)"
check "a picture" "" "$(raw picture)"
check "a PDF" "" "$(raw pdf)"
check "an output saved to a file" "" "$(raw saved)"
check "cat of its own files" "" "$(raw own)"
check "a long diff with an own file" "12 kB" "$(raw mixed)"
check "long stderr" "12 kB" "$(raw err)"
check "a second warning in 5 minutes" "" "$(COORD_REPEAT_SEC=300 raw bash)"
state=$(ls "$w"/coordinator-context-*/c.json)
old=$(cat "$state"); : >"$state"; check "a damaged state file" "12 kB" "$(raw bash)"
check "the state is the same after a full read" "$(python3 -c 'import json,sys;d=json.loads(sys.argv[1]);print(d["offset"],d["agents"],d["tokens"])' "$old")" \
  "$(python3 -c 'import json,sys;d=json.load(open(sys.argv[1]));print(d["offset"],d["agents"],d["tokens"])' "$state")"
echo '{"usage" broken' >>"$w/c.jsonl"; check "a broken line" "12 kB" "$(raw bash)"
printf '{"type":"assistant","isSidechain":true,"message":{"usage":{"input_tokens":999000}}}\n' >>"$w/c.jsonl"; check "a side chain" "" "$(raw hidden)"
printf '{"type":"assistant","message":{"usage":{"input_tokens":1,"cache_creation_input_tokens":300000}}}' >>"$w/c.jsonl"; check "half a line" "" "$(raw hidden)"
echo >>"$w/c.jsonl"; check "cache creation counts" "300k" "$(raw hidden)"
row 1000 Agent >"$w/c.jsonl"; check "a shorter transcript starts again" "" "$(raw bash)"
{ row 1000 Agent; row 1000 Agent; row 1000 Agent; } >"$w/par.jsonl"
for i in $(seq 40); do call par 12000 /a.rs "" >"$w/par.$i" & done; wait
check "40 parallel calls: no lost warning" "40" "$(cat "$w"/par.[0-9]* | grep -c '12 kB' | tr -d ' ')"
check "a bad setting: exit 0" "0" "$(COORD_READ_BYTES=5k raw bash; echo $?)"
printf 'not json' | python3 "$hook"; check "bad input: exit 0" "0" "$?"
check "no transcript" "" "$(call none 12000 /a.rs "")"
echo "$n checks"; exit $bad
