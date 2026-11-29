#!/bin/sh
# Claude Code PreToolUse hook for Edit|Write. Exit 2 blocks the edit (stderr is shown to the agent).
# Protects the files that make a test or a gate pass, AGENTS.md "Ways to hurt yourself" 3:
#   testdata/golden/**/expect*.json, snapshot*.json, tools/size-baseline.json, .github/workflows/**
# The owner allows an intended change with LW_ALLOW_GOLDEN=1 in the session environment.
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
pats = [
    r"/testdata/golden/.+/(expect|snapshot)[^/]*\.json$",
    r"/tools/size-baseline\.json$",
    r"/\.github/workflows/.+",
]
hit = any(re.search(p, x) for x in (absf, os.path.realpath(absf)) for p in pats)
print("protected" if hit else "free")
') || block "cannot parse the hook input (python3 or JSON problem); edit not checked"
case "$verdict" in
  free) exit 0 ;;
  protected)
    [ "${LW_ALLOW_GOLDEN:-}" = 1 ] && exit 0
    block "golden files, tools/size-baseline.json and workflows change only on purpose; the owner sets LW_ALLOW_GOLDEN=1" ;;
  *) block "unexpected guard result; edit not checked" ;;
esac
