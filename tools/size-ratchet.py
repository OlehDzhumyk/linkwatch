#!/usr/bin/env python3
"""Function size ratchet: no new long function, and the listed old ones may only shrink.

Limit (see AGENTS.md, "Size rules"): a function has at most `fn_max` lines (clippy::too_many_lines,
threshold in clippy.toml). Old offenders are listed in tools/size-baseline.json with their size.
File sizes are the ak ratchet rules file-lines and test-file-lines (.agent-kit.toml, task 0327).
It stays a script because ak counts long functions per file, not their lines, and its clippy rule
would compile on every `ak ratchet check` (the Mac cannot).

Usage (one clippy run feeds all steps; --force-warn keeps "-D warnings" from turning the size
lint into an error, so only this script judges it):
  cargo clippy --all-targets --message-format=json -- -D warnings --force-warn clippy::too_many_lines \
      >clippy.json
  tools/size-ratchet.py render < clippy.json   # print the human diagnostics (not the size lint)
  tools/size-ratchet.py check < clippy.json    # CI: fail on a new or grown offender
  tools/size-ratchet.py update < clippy.json   # after a fix: write the smaller sizes
  tools/size-ratchet.py update --rekey < clippy.json   # after a pure move: new keys, same sizes

Standard library only.
"""
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BASELINE = ROOT / "tools" / "size-baseline.json"
FN_RE = re.compile(r"\bfn\s+([A-Za-z_][A-Za-z0-9_]*)")
LINES_RE = re.compile(r"too many lines \((\d+)/(\d+)\)")


def long_functions(clippy_json: str) -> dict[str, int]:
    """`path::fn` -> lines, from clippy JSON messages (same name twice in a file gets `#2`)."""
    found: dict[tuple[str, int], tuple[str, int]] = {}
    for msg in messages(clippy_json):
        if msg.get("reason") != "compiler-message":
            continue
        m = msg["message"]
        if (m.get("code") or {}).get("code") != "clippy::too_many_lines":
            continue
        span = m["spans"][0]
        n = LINES_RE.search(m["message"])
        if not n:
            continue
        path, start = span["file_name"], span["line_start"]
        src = (ROOT / path).read_text(encoding="utf-8").splitlines()
        name = next((g.group(1) for g in (FN_RE.search(src[i]) for i in range(start - 1, min(start + 5, len(src)))) if g), "?")
        found[(path, start)] = (name, int(n.group(1)))
    out: dict[str, int] = {}
    for (path, _), (name, lines) in sorted(found.items()):
        key, k = f"{path}::{name}", 2
        while key in out:
            key, k = f"{path}::{name}#{k}", k + 1
        out[key] = lines
    return out


def messages(clippy_json: str):
    """The JSON objects of cargo's output (other lines are skipped)."""
    for line in clippy_json.splitlines():
        try:
            yield json.loads(line)
        except ValueError:
            continue


def render(clippy_json: str, quiet=frozenset({"clippy::too_many_lines"})) -> None:
    """Print the rendered compiler diagnostics, except the `quiet` lints, as plain cargo would."""
    for msg in messages(clippy_json):
        if msg.get("reason") != "compiler-message":
            continue
        m = msg["message"]
        if (m.get("code") or {}).get("code") not in quiet and m.get("rendered"):
            print(m["rendered"], end="", file=sys.stderr)


def compare(kind: str, now: dict[str, int], allowed: dict[str, int]) -> list[str]:
    errors = []
    for key, size in now.items():
        if key not in allowed:
            errors.append(f"new long {kind}: {key} has {size} lines. Split it (AGENTS.md, Size rules).")
        elif size > allowed[key]:
            errors.append(f"{kind} grew: {key} has {size} lines, the baseline allows {allowed[key]}. Shrink it.")
    return errors


def main() -> int:
    mode = sys.argv[1] if len(sys.argv) > 1 else "check"
    text = sys.stdin.read()
    if mode == "render":
        render(text)
        return 0
    if not any(m.get("reason") == "build-finished" for m in messages(text)):
        print("size-ratchet: no clippy JSON on stdin (did cargo clippy run with --message-format=json?)")
        return 2
    cfg = json.loads(BASELINE.read_text(encoding="utf-8"))
    fns = long_functions(text)
    if mode == "update":
        old = cfg["functions"]
        grown = [k for k, v in fns.items() if k in old and v > old[k]]
        new = [k for k in fns if k not in old]
        if grown or (new and "--rekey" not in sys.argv):
            print(f"refused: functions {grown + new} grew or are new; fix them, or use --rekey after a pure move")
            return 1
        cfg["functions"] = dict(sorted(fns.items()))
        BASELINE.write_text(json.dumps(cfg, indent=2) + "\n", encoding="utf-8")
        print(f"baseline: {len(fns)} functions")
        return 0
    errors = compare("function", fns, cfg["functions"])
    shrunk = [k for k, v in cfg["functions"].items() if fns.get(k, 0) < v]
    for e in errors:
        print(f"size-ratchet: {e}")
    if shrunk:
        print(f"size-ratchet: {len(shrunk)} baseline entr(y/ies) shrank; run `tools/size-ratchet.py update` to lock it in.")
    print(f"size-ratchet: {len(fns)} long functions (all in the baseline)" if not errors else "size-ratchet: FAILED")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
