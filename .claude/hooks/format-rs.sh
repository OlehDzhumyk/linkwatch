#!/bin/sh
# Claude Code PostToolUse hook for Edit|Write: run rustfmt on an edited .rs file, so cargo fmt
# --check in CI stays green. Does nothing without rustfmt (the Mac cannot build). Never blocks:
# always exit 0. rustfmt reads rustfmt.toml found above the file, with the edition.
# Tests: guard.test.sh.
set -u
command -v rustfmt >/dev/null 2>&1 || exit 0
f=$(python3 -I -c '
import json, sys
f = json.load(sys.stdin)["tool_input"].get("file_path", "")
print(f.replace("\n", " ") if isinstance(f, str) else "")
' 2>/dev/null) || exit 0
case "$f" in
  *.rs) if [ -f "$f" ]; then rustfmt "$f" >/dev/null 2>&1; fi ;;
esac
exit 0
