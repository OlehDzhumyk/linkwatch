#!/usr/bin/env python3
"""Clippy ratchet: no new unwrap, expect or lossy cast in non-test code; old ones may only shrink.

Lints (see AGENTS.md, "Size rules"): `unwrap_used`, `expect_used` and the cast lints that can
change a value (`cast_possible_truncation`, `cast_sign_loss`, `cast_possible_wrap`).
Left out on purpose, both are noise here:
  * `cast_precision_loss`: u64/usize -> f64 of tick and byte counts, far below 2^53;
  * `cast_lossless`: `x as u64` from a smaller type never loses anything; it is style only.
Old hits are counted per lint and file in tools/clippy-baseline.json. A hit in test code does not
count: a test file or folder, a `#[cfg(test)]` or `#[test]` item (clippy.toml also skips unwrap
and expect there).

Usage (the same clippy JSON as tools/size-ratchet.py; `flags` makes the lints warnings only, so
"-D warnings" does not fail the run and only this script judges them):
  cargo clippy --all-targets --message-format=json -- -D warnings \\
      --force-warn clippy::too_many_lines $(tools/clippy-ratchet.py flags) >clippy.json
  tools/clippy-ratchet.py render < clippy.json   # print the human diagnostics (not the ratchet lints)
  tools/clippy-ratchet.py check < clippy.json    # CI: fail on a new or grown count
  tools/clippy-ratchet.py update < clippy.json   # after a fix: write the smaller counts
  tools/clippy-ratchet.py update --rekey < clippy.json   # after a pure move: new paths, same counts

Self-test: python3 tools/test_clippy_ratchet.py. Standard library only.
"""
import importlib.util
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BASELINE = ROOT / "tools" / "clippy-baseline.json"
SOURCE_DIR = "src"
LINTS = ("unwrap_used", "expect_used", "cast_possible_truncation", "cast_sign_loss", "cast_possible_wrap")
SIZE_LINT = "clippy::too_many_lines"


def _size_ratchet():
    """tools/size-ratchet.py has a dash in its name: load it by path (JSON reading, test paths, render)."""
    spec = importlib.util.spec_from_file_location("size_ratchet", Path(__file__).with_name("size-ratchet.py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


SIZE = _size_ratchet()

# --- test code ---------------------------------------------------------------------------------

TEST_ATTR = re.compile(r"#\s*\[\s*(?:cfg\s*\(\s*test\s*\)|test|tokio::test)\s*\]")
MOD_DECL = re.compile(r"\bmod\s+([A-Za-z_][A-Za-z0-9_]*)\s*;")
RAW_STRING = re.compile(r'b?r(#*)"')


def skeleton(src: str) -> str:
    """The source with comments, strings and char literals blanked (same length, same lines)."""
    out, i, n = list(src), 0, len(src)

    def blank(a: int, b: int) -> None:
        for k in range(a, min(b, n)):
            if out[k] != "\n":
                out[k] = " "

    while i < n:
        c = src[i]
        if src.startswith("//", i):
            j = src.find("\n", i)
            j = n if j < 0 else j
            blank(i, j)
            i = j
        elif src.startswith("/*", i):
            depth, j = 1, i + 2
            while j < n and depth:
                if src.startswith("/*", j):
                    depth, j = depth + 1, j + 2
                elif src.startswith("*/", j):
                    depth, j = depth - 1, j + 2
                else:
                    j += 1
            blank(i, j)
            i = j
        elif c in "rb" and (i == 0 or not (src[i - 1].isalnum() or src[i - 1] == "_")) and RAW_STRING.match(src, i):
            m = RAW_STRING.match(src, i)
            end = src.find('"' + m.group(1), m.end())
            end = n if end < 0 else end + 1 + len(m.group(1))
            blank(i, end)
            i = end
        elif c == '"':
            j = i + 1
            while j < n and src[j] != '"':
                j += 2 if src[j] == "\\" else 1
            blank(i, j + 1)
            i = j + 1
        elif c == "'":
            # a char literal ('x', '\n', '\u{1F600}'); anything else is a lifetime or a label
            if i + 1 < n and src[i + 1] == "\\":
                j = src.find("'", i + 2)
                end = j + 1 if 0 < j <= i + 12 else i + 1
            elif i + 2 < n and src[i + 2] == "'":
                end = i + 3
            else:
                end = i + 1
            blank(i, end)
            i = end
        else:
            i += 1
    return "".join(out)


def item_end(code: str, start: int) -> tuple[int, int | None]:
    """From `start`, the end of the item: past its `;` or its matching `}`. Also its `;` when it has no body."""
    depth, i, n = 0, start, len(code)
    while i < n:
        c = code[i]
        if c in "([":
            depth += 1
        elif c in ")]":
            depth -= 1
        elif c == ";" and depth == 0:
            return i + 1, i
        elif c == "{" and depth == 0:
            braces = 0
            while i < n:
                braces += {"{": 1, "}": -1}.get(code[i], 0)
                i += 1
                if braces == 0:
                    return i, None
        i += 1
    return n, None


def test_regions(src: str) -> tuple[list[tuple[int, int]], list[str]]:
    """Line ranges (1-based, inclusive) of test items, and the names of `#[cfg(test)] mod x;` files."""
    code = skeleton(src)
    regions, modules = [], []
    for m in TEST_ATTR.finditer(code):
        end, semi = item_end(code, m.end())
        regions.append((code.count("\n", 0, m.start()) + 1, code.count("\n", 0, end) + 1))
        if semi is not None:
            decl = MOD_DECL.search(code, m.end(), semi + 1)
            if decl:
                modules.append(decl.group(1))
    return regions, modules


def module_files(path: str, names: list[str]) -> list[str]:
    """The files of out-of-line modules `mod name;` declared in `path`."""
    p = Path(path)
    base = p.parent if p.name in ("mod.rs", "main.rs", "lib.rs") else p.parent / p.stem
    return [f"{base / n}.rs" for n in names] + [f"{base / n}/mod.rs" for n in names]


class TestCode:
    """Which source lines are test code. Built once from the files under `src/`."""

    def __init__(self, root: Path):
        self.regions: dict[str, list[tuple[int, int]]] = {}
        self.files: set[str] = set()
        for p in sorted((root / SOURCE_DIR).rglob("*.rs")) if (root / SOURCE_DIR).is_dir() else []:
            rel = p.relative_to(root).as_posix()
            regions, modules = test_regions(p.read_text(encoding="utf-8"))
            self.regions[rel] = regions
            self.files.update(module_files(rel, modules))

    def covers(self, path: str, line: int) -> bool:
        return (
            SIZE.is_test(path)
            or path in self.files
            or any(a <= line <= b for a, b in self.regions.get(path, ()))
        )


# --- counting and comparing --------------------------------------------------------------------


def flags() -> str:
    return " ".join(f"--force-warn clippy::{lint}" for lint in LINTS)


def counts(clippy_json: str, root: Path = ROOT) -> dict[str, dict[str, int]]:
    """{lint: {path: hits}} for the ratchet lints, in non-test code of `src/`, each place once."""
    tests, seen = TestCode(root), set()
    out: dict[str, dict[str, int]] = {lint: {} for lint in LINTS}
    for msg in SIZE.messages(clippy_json):
        if msg.get("reason") != "compiler-message":
            continue
        m = msg["message"]
        code = (m.get("code") or {}).get("code") or ""
        lint = code.removeprefix("clippy::")
        primary = [s for s in m.get("spans", []) if s.get("is_primary")]
        if not code.startswith("clippy::") or lint not in LINTS or not primary:
            continue
        span = primary[0]
        path, line = span["file_name"], span["line_start"]
        key = (lint, path, line, span["column_start"])
        if not path.startswith(SOURCE_DIR + "/") or key in seen or tests.covers(path, line):
            continue
        seen.add(key)
        out[lint][path] = out[lint].get(path, 0) + 1
    return {lint: dict(sorted(files.items())) for lint, files in out.items()}


def compare(now: dict[str, dict[str, int]], allowed: dict[str, dict[str, int]]) -> list[str]:
    errors = []
    for lint, files in now.items():
        for path, hits in files.items():
            base = allowed.get(lint, {}).get(path)
            if base is None:
                errors.append(f"new {lint} in {path}: {hits} hit(s), the baseline has none. Use `?`, `try_from` or a checked conversion.")
            elif hits > base:
                errors.append(f"{lint} grew in {path}: {hits} hit(s), the baseline allows {base}. Remove the new one (use `?`, `try_from` or a checked conversion).")
    return errors


def shrunk(now: dict[str, dict[str, int]], allowed: dict[str, dict[str, int]]) -> int:
    return sum(1 for lint, files in allowed.items() for path, n in files.items() if now.get(lint, {}).get(path, 0) < n)


def load_baseline(path: Path) -> dict[str, dict[str, int]]:
    data = json.loads(path.read_text(encoding="utf-8")) if path.exists() else {}
    return {lint: dict(data.get(lint, {})) for lint in LINTS}


def totals(data: dict[str, dict[str, int]]) -> str:
    return ", ".join(f"{lint} {sum(files.values())}" for lint, files in data.items())


def run(mode: str, text: str, root: Path = ROOT, baseline: Path = BASELINE, rekey: bool = False) -> tuple[int, list[str]]:
    """The work of `check` and `update`: the exit code and the lines to print."""
    if not any(m.get("reason") == "build-finished" for m in SIZE.messages(text)):
        return 2, ["clippy-ratchet: no clippy JSON on stdin (did cargo clippy run with --message-format=json?)"]
    now, allowed = counts(text, root), load_baseline(baseline)
    if mode == "update":
        problems = compare(now, allowed)
        if problems and not rekey:
            return 1, ["refused: counts grew or are new; fix them, or use --rekey after a pure move"] + problems
        baseline.write_text(json.dumps(now, indent=2) + "\n", encoding="utf-8")
        return 0, [f"baseline: {totals(now)}"]
    errors = compare(now, allowed)
    lines = [f"clippy-ratchet: {e}" for e in errors]
    if shrunk(now, allowed):
        lines.append(f"clippy-ratchet: {shrunk(now, allowed)} baseline entr(y/ies) shrank; run `tools/clippy-ratchet.py update` to lock it in.")
    lines.append("clippy-ratchet: FAILED" if errors else f"clippy-ratchet: {totals(now)} (all in the baseline)")
    return (1 if errors else 0), lines


def main() -> int:
    mode = sys.argv[1] if len(sys.argv) > 1 else "check"
    if mode == "flags":
        print(flags())
        return 0
    text = sys.stdin.read()
    if mode == "render":
        quiet = {SIZE_LINT} | {f"clippy::{lint}" for lint in LINTS}
        SIZE.render(text, quiet)
        return 0
    if mode not in ("check", "update"):
        print(__doc__.split("\n\n")[0], file=sys.stderr)
        return 2
    code, lines = run(mode, text, rekey="--rekey" in sys.argv)
    print("\n".join(lines))
    return code


if __name__ == "__main__":
    sys.exit(main())
