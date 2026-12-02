#!/bin/sh
# Claude Code PostToolUse hook for Edit|Write: run rustfmt on an edited .rs file, so cargo fmt
# --check in CI stays green. Does nothing without rustfmt (the Mac cannot build). Never blocks:
# always exit 0. rustfmt reads rustfmt.toml found above the file. The edition comes from the
# nearest Cargo.toml above the file (package.edition, or workspace.package.edition for
# `edition.workspace = true`); without one, rustfmt decides. Tests: guard.test.sh.
set -u
command -v rustfmt >/dev/null 2>&1 || exit 0
# Line 1: the file. Line 2: its edition ("" if unknown).
parsed=$(cat | python3 -I -c '
import json, os, sys
t = json.load(sys.stdin)["tool_input"]
f = t.get("file_path", "")
f = f if isinstance(f, str) else ""
edition = ""
if f.endswith(".rs"):
    try:
        import tomllib
    except ImportError:
        tomllib = None
    d = os.path.dirname(os.path.abspath(f))
    while tomllib and not edition:
        c = os.path.join(d, "Cargo.toml")
        if os.path.isfile(c):
            try:
                with open(c, "rb") as fh:
                    m = tomllib.load(fh)
            except (OSError, ValueError):
                m = {}
            for e in (m.get("package", {}).get("edition"), m.get("workspace", {}).get("package", {}).get("edition")):
                if isinstance(e, str):
                    edition = e
                    break
        up = os.path.dirname(d)
        if up == d:
            break
        d = up
print(f.replace("\n", " "))
print(edition)
' 2>/dev/null) || exit 0
f=$(printf '%s\n' "$parsed" | sed -n 1p)
edition=$(printf '%s\n' "$parsed" | sed -n 2p)
case "$f" in
  *.rs)
    [ -f "$f" ] || exit 0
    if [ -n "$edition" ]; then rustfmt --edition "$edition" "$f" >/dev/null 2>&1; else rustfmt "$f" >/dev/null 2>&1; fi ;;
esac
exit 0
