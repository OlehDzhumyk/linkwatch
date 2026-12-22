#!/bin/sh
# Table tests for the Claude Code hook in this folder: format-rs.sh (PostToolUse). They feed sample
# hook JSON on stdin and compare the exit code and the rustfmt calls. The Stop, SubagentStop and
# PreCompact hooks are `ak hook stop` and `ak hook precompact` (task 0327); agent-kit tests them.
# No compile, no network, no Docker: python3 and a POSIX shell only. CI runs it (scripts/ci.sh,
# .github/workflows/ci.yml). Run it by hand: sh .claude/hooks/guard.test.sh
set -u
here=$(cd "$(dirname "$0")" && pwd)
fail=0
count=0
repo=/w/linkwatch                      # a fake main checkout

# json TOOL CWD KEY VALUE -> the hook JSON for one tool call
json() {
  python3 -I -c 'import json,sys; print(json.dumps({"tool_name": sys.argv[1], "cwd": sys.argv[2], "tool_input": {sys.argv[3]: sys.argv[4]}}))' "$@"
}

# --- format-rs.sh: a fake rustfmt records its arguments ----------------------------------
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir "$tmp/bin"
printf '#!/bin/sh\necho "$@" >> "%s/calls"\n' "$tmp" >"$tmp/bin/rustfmt"
chmod +x "$tmp/bin/rustfmt"
: >"$tmp/a.rs"
: >"$tmp/notes.md"
fmt_calls() { if [ -f "$tmp/calls" ]; then cat "$tmp/calls"; fi; }
fmt_check() { # LABEL WANT_CALLS INPUT [VAR=value ...]
  label=$1 want=$2 input=$3
  shift 3
  count=$((count + 1))
  rm -f "$tmp/calls"
  printf '%s' "$input" | env "$@" /bin/sh "$here/format-rs.sh" >/dev/null 2>&1
  rc=$?
  [ "$rc" = 0 ] || { echo "FAIL (want exit 0, got $rc): format-rs.sh: $label"; fail=1; }
  [ "$(fmt_calls)" = "$want" ] || { echo "FAIL (want calls '$want', got '$(fmt_calls)'): format-rs.sh: $label"; fail=1; }
}
fmt_in() { fmt_check "$1" "$2" "$(json Edit "$repo" file_path "$1")" PATH="$tmp/bin:$PATH"; }
mkdir -p "$tmp/ws/c/src"
printf '[package]\nname = "c"\nedition = "2021"\n' >"$tmp/ws/c/Cargo.toml"
: >"$tmp/ws/c/src/b.rs"
fmt_in "$tmp/a.rs" "$tmp/a.rs"
fmt_in "$tmp/ws/c/src/b.rs" "$tmp/ws/c/src/b.rs"
fmt_in "$tmp/notes.md" ""
fmt_in "$tmp/missing.rs" ""
fmt_check 'not JSON' "" 'this is not json' PATH="$tmp/bin:$PATH"
fmt_check 'no tool_input' "" '{}' PATH="$tmp/bin:$PATH"
fmt_check 'no rustfmt on PATH' "" "$(json Edit "$repo" file_path "$tmp/a.rs")" PATH=/nonexistent

# The hook gives rustfmt no edition (row b.rs): rustfmt.toml must hold the one of the workspace.
edition() { sed -n 's/^edition = "\(.*\)"$/\1/p' "$here/../../$1" | sort -u; }
count=$((count + 1))
[ -n "$(edition rustfmt.toml)" ] && [ "$(edition rustfmt.toml)" = "$(edition Cargo.toml)" ] ||
  { echo "FAIL: edition '$(edition rustfmt.toml)' in rustfmt.toml, '$(edition Cargo.toml)' in Cargo.toml"; fail=1; }

[ "$fail" = 0 ] && echo "guard tests: $count ok"
exit "$fail"
