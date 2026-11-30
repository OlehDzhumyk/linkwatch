#!/usr/bin/env python3
"""Size ratchet: no new long function or file, and the listed old ones may only shrink.

Limits (see AGENTS.md, "Size rules"):
  * a function: at most `fn_max` lines (clippy::too_many_lines, threshold in clippy.toml);
  * a source file: at most `file_max` lines (`test_file_max` for test files).
Old offenders are listed in tools/size-baseline.json with their current size.

Usage (one clippy run feeds all three; --force-warn keeps "-D warnings" from turning the size
lint into an error, so only this script judges it):
  cargo clippy --all-targets --message-format=json -- -D warnings --force-warn clippy::too_many_lines \
      >clippy.json
  tools/size-ratchet.py render < clippy.json   # print the human diagnostics (not the size lint)
  tools/size-ratchet.py check < clippy.json    # CI: fail on a new or grown offender
  tools/size-ratchet.py update < clippy.json   # after a fix: write the smaller sizes
  tools/size-ratchet.py update --rekey < clippy.json   # after a pure move: new paths, same sizes

Standard library only.
"""
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BASELINE = ROOT / "tools" / "size-baseline.json"
SOURCES = [("src", "*.rs"), ("crates", "*.rs"), ("src/web/ui/src", "*.ts")]
GENERATED = ("src/web/ui/src/api/",)
# Flat key -> text tables: one file per language keeps the EN/UK parity check simple.
DATA_FILES = ("src/web/ui/src/locale_en.ts", "src/web/ui/src/locale_uk.ts")
FN_RE = re.compile(r"\bfn\s+([A-Za-z_][A-Za-z0-9_]*)")
LINES_RE = re.compile(r"too many lines \((\d+)/(\d+)\)")


def is_test(path: str) -> bool:
    name = Path(path).name
    return "/tests/" in path or name in ("tests.rs", "test_util.rs") or name.endswith("_tests.rs")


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
    """Print the rendered compiler diagnostics, except the `quiet` lints, as plain cargo would.
    tools/clippy-ratchet.py also silences its own lints (the CI step uses its `render`)."""
    for msg in messages(clippy_json):
        if msg.get("reason") != "compiler-message":
            continue
        m = msg["message"]
        if (m.get("code") or {}).get("code") not in quiet and m.get("rendered"):
            print(m["rendered"], end="", file=sys.stderr)


def long_files(cfg: dict) -> dict[str, int]:
    out = {}
    for base, pattern in SOURCES:
        for p in sorted((ROOT / base).rglob(pattern)) if (ROOT / base).is_dir() else []:
            rel = p.relative_to(ROOT).as_posix()
            if rel.startswith(GENERATED) or rel in DATA_FILES or "/node_modules/" in rel or "/dist/" in rel:
                continue
            lines = sum(1 for _ in p.open(encoding="utf-8"))
            limit = cfg["test_file_max"] if is_test(rel) else cfg["file_max"]
            if lines > limit:
                out[rel] = lines
    return out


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
    fns, files = long_functions(text), long_files(cfg)
    if mode == "update":
        rekey = "--rekey" in sys.argv
        for kind, now in (("functions", fns), ("files", files)):
            old = cfg[kind]
            grown = [k for k, v in now.items() if k in old and v > old[k]]
            new = [k for k in now if k not in old]
            if grown or (new and not rekey):
                print(f"refused: {kind} {grown + new} grew or are new; fix them, or use --rekey after a pure move")
                return 1
            cfg[kind] = dict(sorted(now.items()))
        BASELINE.write_text(json.dumps(cfg, indent=2) + "\n", encoding="utf-8")
        print(f"baseline: {len(fns)} functions, {len(files)} files")
        return 0
    errors = compare("function", fns, cfg["functions"]) + compare("file", files, cfg["files"])
    shrunk = [k for k, v in {**cfg["functions"], **cfg["files"]}.items() if (fns | files).get(k, 0) < v]
    for e in errors:
        print(f"size-ratchet: {e}")
    if shrunk:
        print(f"size-ratchet: {len(shrunk)} baseline entr(y/ies) shrank; run `tools/size-ratchet.py update` to lock it in.")
    print(f"size-ratchet: {len(fns)} long functions, {len(files)} long files (all in the baseline)" if not errors else "size-ratchet: FAILED")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
