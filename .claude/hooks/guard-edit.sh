#!/bin/sh
# Claude Code PreToolUse hook for Read|Edit|Write. Exit 2 blocks the call (stderr is shown to the agent).
# Protects secrets: any .env or .env.<name> file, except .env.example. Golden files and the size
# baseline are guarded by CI trailers (tools/check-trailers.py), not here.
# Fails closed: input it cannot read or parse blocks the edit. Tests: .claude/hooks/guard.test.sh.
set -u
block() { printf 'BLOCKED by .claude/hooks/guard-edit.sh: %s\n' "$1" >&2; exit 2; }
input=$(cat) || block "cannot read the hook input; edit not checked"
# Prints "protected" for a protected path, "free" otherwise. Both the normalised path and the
# real path (symlinks, /private/var) are checked, so .. and links do not hide a target.
verdict=$(printf '%s' "$input" | python3 -I -c '
import json, os, re, sys
d = json.load(sys.stdin)
t = d["tool_input"]
f = t.get("file_path", "")
cwd = d.get("cwd", "") or os.getcwd()
if not isinstance(f, str) or not isinstance(cwd, str):
    raise TypeError("file_path and cwd must be strings")
if not f:
    print("free")
    sys.exit(0)
absf = os.path.normpath(os.path.join(cwd, f))
def secret(x):
    b = os.path.basename(x)
    return (b == ".env" or b.startswith(".env.")) and b != ".env.example"
hit = any(secret(x) for x in (absf, os.path.realpath(absf)))
print("protected" if hit else "free")
') || block "cannot parse the hook input (python3 or JSON problem); edit not checked"
case "$verdict" in
  free) exit 0 ;;
  protected)
    block ".env files hold secrets; do not read or write them" ;;
  *) block "unexpected guard result; edit not checked" ;;
esac
