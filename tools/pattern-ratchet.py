#!/usr/bin/env python3
"""Pattern ratchet: a repeated mistake in Rust code ends in a check that names the fix (task 0157).

A rule counts one pattern per file. The counts of today are in tools/pattern-baseline.json,
`{ "<rule id>": { "<path>": <count> } }`. A count may go down. It may not go up, and a file that
is not in the baseline may not appear. The message names the rule, the file, `+N` and the fix.

Rules (data in RULES below): id, regex, scope (`prod`, `test` or `all`), fix text.
  unwrap      `.unwrap()` in prod code
  test-sleep  `thread::sleep` or `time::sleep` in test code
  allow       `#[allow(` and `#![allow(` anywhere
  unsafe      the word `unsafe` anywhere (the crate forbids it; `unsafe_code` is another word)

Test code is: a file under a `tests/` directory, a file named `tests.rs`, `test_util.rs` or `*_tests.rs` (as in tools/size-ratchet.py), and
everything after a `#[cfg(test)]` line at column 0 to the end of the file (the repo puts test
modules last). A `#[cfg(test)]` that decorates an out-of-line item (`mod tests;` ends with `;`)
starts no tail: prod code may follow it. An indented `#[cfg(test)]` (a method) starts no tail.
Comments and string literals are blanked before the match, so prose that names a pattern is free.
A multi-line string or a block comment is not seen.

Inline exception, on the offending line:  `// ratchet-allow(<rule id>): <reason> until YYYY-MM-DD`.
The line is not counted up to and including that date. After it, `check` fails with the file and
line. A malformed exception (no reason, no date, unknown rule) fails too.

Usage:
  tools/pattern-ratchet.py check [--today YYYY-MM-DD]   CI: fail on more occurrences
  tools/pattern-ratchet.py update [--rekey]             write the baseline; lower counts only
Both take `--root DIR` and `--baseline FILE` (the self-test uses them). `update` creates a missing
baseline. It refuses a larger count or a new file, except with `--rekey` after a move: new files
whose counts each fit a removed file of the same rule. Raising the baseline by hand needs the
`Baseline-change: <reason>` trailer (tools/check-trailers.py).

Standard library only.
"""
import argparse
import datetime
import json
import os
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BASELINE = ROOT / "tools" / "pattern-baseline.json"
SKIP_DIRS = {"target", "node_modules", "dist", "__pycache__"}  # hidden directories are skipped too


class Rule:
    def __init__(self, rid: str, regex: str, scope: str, fix: str):
        self.id, self.regex, self.scope, self.fix = rid, re.compile(regex), scope, fix


RULES = [
    Rule("unwrap", r"\.unwrap\(\)", "prod",
         "return the error with `?` or a typed error; `expect` is for tests only (the deny lint covers it in prod)"),
    Rule("test-sleep", r"\b(?:thread|time)::sleep\b", "test",
         "wait on an event or a channel, or use `tokio::time::pause` and `advance`; a sleep makes a slow, flaky test"),
    Rule("allow", r"#!?\[allow\(", "all",
         "fix the lint, or write `#[expect(<lint>, reason = \"...\")]` so the attribute fails when it is not needed"),
    Rule("unsafe", r"\bunsafe\b", "all",
         "there is none: the crate has `#![forbid(unsafe_code)]`; use a safe API"),
]
RULE_IDS = [r.id for r in RULES]
EXCEPTION_RE = re.compile(r"ratchet-allow\(([^)]*)\)")
EXCEPTION_FULL_RE = re.compile(r"ratchet-allow\(([A-Za-z0-9_-]+)\):\s*(\S.*?)\s+until\s+(\d{4}-\d{2}-\d{2})\b")
# A comment to the end of the line, a string literal, or a char literal, in the order they start.
BLANK_RE = re.compile(r"//.*|\"(?:\\.|[^\"\\])*\"|'(?:\\.|[^'\\])'")


def is_test_file(rel: str) -> bool:
    p = Path(rel)
    return "tests" in p.parts[:-1] or p.name in ("tests.rs", "test_util.rs") or p.name.endswith("_tests.rs")


def tail_start(lines: list[str]) -> int:
    """Index of the first line of the `#[cfg(test)]` tail, or len(lines) when the file has none."""
    for i, line in enumerate(lines):
        if not line.startswith("#[cfg(test)]"):
            continue
        j = i + 1
        while j < len(lines) and (not lines[j].strip() or lines[j].lstrip().startswith(("#[", "//"))):
            j += 1
        item = lines[j].rstrip() if j < len(lines) else ""
        if not item.endswith(";"):
            return i
    return len(lines)


def blank(line: str) -> str:
    return BLANK_RE.sub('""', line)


def rust_files(root: Path):
    for dirpath, dirs, files in os.walk(root):
        dirs[:] = sorted(d for d in dirs if d not in SKIP_DIRS and not d.startswith("."))
        for name in sorted(files):
            if name.endswith(".rs"):
                yield Path(dirpath, name)


def exceptions_of(line: str, today: datetime.date):
    """(rule ids excused on this line, list of problems) from the `ratchet-allow` marks of a line."""
    excused, problems = set(), []
    for mark in EXCEPTION_RE.finditer(line):
        full = EXCEPTION_FULL_RE.match(line, mark.start())
        if not full or full.group(1) not in RULE_IDS:
            problems.append("malformed exception: write `ratchet-allow(<rule id>): <reason> until YYYY-MM-DD` with one of "
                            + ", ".join(RULE_IDS))
            continue
        try:
            until = datetime.date.fromisoformat(full.group(3))
        except ValueError:
            problems.append(f"malformed exception: {full.group(3)} is not a date")
            continue
        if until < today:
            problems.append(f"exception for `{full.group(1)}` expired on {until}: fix the code or renew it with a new reason")
        else:
            excused.add(full.group(1))
    return excused, problems


def scan(root: Path, today: datetime.date):
    """(counts {rule: {path: n}}, lines {(rule, path): [line numbers]}, problems [text])."""
    counts: dict[str, dict[str, int]] = {rid: {} for rid in RULE_IDS}
    where: dict[tuple[str, str], list[int]] = {}
    problems: list[str] = []
    for path in rust_files(root):
        rel = path.relative_to(root).as_posix()
        lines = path.read_text(encoding="utf-8", errors="replace").splitlines()
        whole_file_is_test = is_test_file(rel)
        tail = 0 if whole_file_is_test else tail_start(lines)
        for n, raw in enumerate(lines):
            excused, bad = exceptions_of(raw, today)
            problems += [f"{rel}:{n + 1}: {text}" for text in bad]
            code = blank(raw)
            in_test = n >= tail
            for rule in RULES:
                if rule.id in excused or rule.scope == ("prod" if in_test else "test"):
                    continue
                hits = len(rule.regex.findall(code))
                if hits:
                    counts[rule.id][rel] = counts[rule.id].get(rel, 0) + hits
                    where.setdefault((rule.id, rel), []).append(n + 1)
    return counts, where, problems


def load_baseline(path: Path) -> dict[str, dict[str, int]]:
    data = json.loads(path.read_text(encoding="utf-8")) if path.exists() else {}
    return {rid: dict(data.get(rid, {})) for rid in RULE_IDS}


def compare(now, base, where) -> list[str]:
    errors = []
    for rule in RULES:
        for rel, n in sorted(now[rule.id].items()):
            old = base[rule.id].get(rel, 0)
            if n <= old:
                continue
            shown = ", ".join(str(x) for x in where[(rule.id, rel)][:6])
            known = f"baseline {old}" if rel in base[rule.id] else "not in the baseline"
            errors.append(f"{rule.id}: {rel} +{n - old} (now {n}, {known}; lines {shown}). Fix: {rule.fix}.")
    return errors


def rekey_ok(now: dict[str, int], old: dict[str, int]) -> bool:
    """New files are a move when their counts, largest first, each fit a removed file's count."""
    added = sorted((n for k, n in now.items() if k not in old), reverse=True)
    gone = sorted((n for k, n in old.items() if k not in now), reverse=True)
    grown = [k for k, n in now.items() if k in old and n > old[k]]
    return not grown and len(gone) >= len(added) and all(g >= a for g, a in zip(gone, added))


def update(now, base, baseline_path: Path, rekey: bool) -> int:
    first = not baseline_path.exists()
    for rule in RULES:
        grown = [k for k, n in now[rule.id].items() if n > base[rule.id].get(k, 0)]
        if grown and not first and not (rekey and rekey_ok(now[rule.id], base[rule.id])):
            print(f"pattern-ratchet: refused: {rule.id} grew or has new files {grown}; fix them, "
                  "or use --rekey after a pure move")
            return 1
    baseline_path.parent.mkdir(parents=True, exist_ok=True)
    baseline_path.write_text(
        json.dumps({r: dict(sorted(now[r].items())) for r in RULE_IDS}, indent=2) + "\n", encoding="utf-8")
    print("pattern-ratchet: baseline written: " + ", ".join(f"{r} {sum(now[r].values())}" for r in RULE_IDS))
    return 0


def check(now, base, where, problems) -> int:
    errors = compare(now, base, where)
    shrunk = [(r, k) for r in RULE_IDS for k, n in base[r].items() if now[r].get(k, 0) < n]
    for text in problems + errors:
        print(f"pattern-ratchet: FAIL {text}")
    if shrunk:
        print(f"pattern-ratchet: {len(shrunk)} baseline entr(y/ies) shrank; run `tools/pattern-ratchet.py update` to lock it in.")
    failed = bool(problems or errors)
    total = ", ".join(f"{r} {sum(now[r].values())}" for r in RULE_IDS)
    print("pattern-ratchet: FAILED" if failed else f"pattern-ratchet: ok ({total}; none above the baseline)")
    return 1 if failed else 0


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("mode", choices=["check", "update"])
    ap.add_argument("--today", type=datetime.date.fromisoformat, default=None, help="YYYY-MM-DD (tests)")
    ap.add_argument("--rekey", action="store_true", help="update: accept moved files")
    ap.add_argument("--root", type=Path, default=ROOT)
    ap.add_argument("--baseline", type=Path, default=None)
    args = ap.parse_args(argv)
    baseline_path = args.baseline or args.root / "tools" / "pattern-baseline.json"
    now, where, problems = scan(args.root, args.today or datetime.date.today())
    base = load_baseline(baseline_path)
    if args.mode == "update":
        for text in problems:
            print(f"pattern-ratchet: warning: {text}")
        return update(now, base, baseline_path, args.rekey)
    if not baseline_path.exists():
        print(f"pattern-ratchet: FAIL no baseline {baseline_path}; run `tools/pattern-ratchet.py update` once")
        return 1
    return check(now, base, where, problems)


if __name__ == "__main__":
    sys.exit(main())
