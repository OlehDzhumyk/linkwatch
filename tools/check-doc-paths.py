#!/usr/bin/env python3
"""Doc path ratchet: a doc that names a repo path that does not exist ends in a check (task 0177).

A move or a delete leaves old paths in prose, and no type or test sees them. This check reads
`AGENTS.md`, `docs/*.md` and `docs/process/*.md`. ADRs (`docs/adr/`) and task files are history
and are not read. Fenced code blocks are skipped. In the rest, every backticked token that
starts with `src/`, `crates/`, `tools/`, `scripts/`, `docs/`, `.claude/` or `.github/` must
exist, unless it holds `<`, `*` or a space (a placeholder, a glob, a command). A choice
`src/{a.rs,b/}` stands for `src/a.rs` and `src/b/`: each one must exist, and the message names
the one that is missing.

The misses of today are in tools/doc-paths-baseline.json, `{ "<token>": { "<doc>": <count> } }`.
A count may go down. It may not go up, and a token that is not in the baseline for that doc may
not appear. The message names the doc, the line, the token and the fix. Raising the baseline by
hand needs the `Baseline-change: <reason>` trailer (tools/check-trailers.py). After a rename of
a doc, move its keys by hand: the same token and counts under the new doc name need no trailer.

Inline exception, on the line of the token (a deliberate miss, such as a file that is not written yet):
  <!-- doc-path-allow: <reason> until YYYY-MM-DD -->
The tokens of that line are not counted up to and including that date. After it, `check` fails
with the doc and the line. A malformed exception (no reason, no date, not a date) fails too.

Usage:
  tools/check-doc-paths.py check [--today YYYY-MM-DD]   CI: fail on a new miss
  tools/check-doc-paths.py update                       write the baseline; lower counts only
Both take `--root DIR` and `--baseline FILE` (the self-test uses them). `update` creates a
missing baseline. It refuses a miss that is new or more frequent than the baseline.
Self-test: python3 tools/test_check_doc_paths.py. Standard library only.
"""
import argparse
import datetime
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BASELINE = ROOT / "tools" / "doc-paths-baseline.json"
PREFIXES = ("src/", "crates/", "tools/", "scripts/", "docs/", ".claude/", ".github/")
SKIPPED_CHARS = ("<", "*", " ")  # a placeholder, a glob, a command: not one path
FIX = "update the path, or delete the line"
TOKEN_RE = re.compile(r"`([^`\n]+)`")
FENCE_STARTS = ("```", "~~~")
MARK_RE = re.compile(r"<!--\s*doc-path-allow\b")
MARK_FULL_RE = re.compile(r"<!--\s*doc-path-allow:\s*(\S.*?)\s+until\s+(\d{4}-\d{2}-\d{2})\s*-->")

BRACE_RE = re.compile(r"\{([^{}]*)\}")

Counts = dict[str, dict[str, int]]  # {token: {doc: count}}


def doc_files(root: Path) -> list[Path]:
    """The docs that are read, in a fixed order."""
    found = [root / "AGENTS.md"] + sorted(root.glob("docs/*.md")) + sorted(root.glob("docs/process/*.md"))
    return [p for p in found if p.is_file()]


def is_path_token(token: str) -> bool:
    return token.startswith(PREFIXES) and not any(c in token for c in SKIPPED_CHARS)


def exception_of(line: str, today: datetime.date):
    """(line is excused, problem text or None) for the `doc-path-allow` mark of a line."""
    if not MARK_RE.search(line):
        return False, None
    full = MARK_FULL_RE.search(line)
    if not full:
        return False, "malformed exception: write `<!-- doc-path-allow: <reason> until YYYY-MM-DD -->`"
    try:
        until = datetime.date.fromisoformat(full.group(2))
    except ValueError:
        return False, f"malformed exception: {full.group(2)} is not a date"
    if until < today:
        return False, f"exception expired on {until}: fix the path or renew the exception with a new reason"
    return True, None


def expand(token: str) -> list[str]:
    """`src/{a,b}/x` -> [`src/a/x`, `src/b/x`] (nested choices too)."""
    m = BRACE_RE.search(token)
    if not m:
        return [token]
    return [t for alt in m.group(1).split(",") for t in expand(token[: m.start()] + alt + token[m.end():])]


def tokens_of(lines: list[str]):
    """(line number, line, token) of every path token outside fenced code blocks."""
    fenced = False
    for n, line in enumerate(lines, 1):
        if line.lstrip().startswith(FENCE_STARTS):
            fenced = not fenced
        elif not fenced:
            for found in TOKEN_RE.finditer(line):
                if is_path_token(found.group(1)):
                    for path in expand(found.group(1)):
                        yield n, line, path


def scan(root: Path, today: datetime.date):
    """(counts {token: {doc: n}}, lines {(token, doc): [line numbers]}, problems [text]) of the missing paths."""
    counts: Counts = {}
    where: dict[tuple[str, str], list[int]] = {}
    problems: list[str] = []
    for path in doc_files(root):
        rel = path.relative_to(root).as_posix()
        lines = path.read_text(encoding="utf-8", errors="replace").splitlines()
        marks = {}
        for n, line in enumerate(lines, 1):
            marks[n], problem = exception_of(line, today)
            if problem:
                problems.append(f"{rel}:{n}: {problem}")
        for n, _line, token in tokens_of(lines):
            if marks[n] or (root / token).exists():
                continue
            counts.setdefault(token, {})[rel] = counts.get(token, {}).get(rel, 0) + 1
            where.setdefault((token, rel), []).append(n)
    return counts, where, problems


def load_baseline(path: Path) -> Counts:
    return json.loads(path.read_text(encoding="utf-8")) if path.exists() else {}


def compare(now: Counts, base: Counts, where) -> list[str]:
    errors = []
    for token, docs in sorted(now.items()):
        for rel, n in sorted(docs.items()):
            old = base.get(token, {}).get(rel, 0)
            if n <= old:
                continue
            known = f"baseline {old}" if old else "not in the baseline"
            for line in where[(token, rel)][old:]:  # the later uses are the new ones
                errors.append(f"{rel}:{line}: `{token}` does not exist (+{n - old} in this doc, {known}). Fix: {FIX}.")
    return errors


def shrunk(now: Counts, base: Counts) -> int:
    return sum(1 for token, docs in base.items() for rel, n in docs.items() if now.get(token, {}).get(rel, 0) < n)


def check(now: Counts, base: Counts, where, problems: list[str]) -> int:
    errors = compare(now, base, where)
    for text in problems + errors:
        print(f"check-doc-paths: FAIL {text}")
    if shrunk(now, base):
        print(f"check-doc-paths: {shrunk(now, base)} baseline entr(y/ies) shrank; run `tools/check-doc-paths.py update` to lock it in.")
    failed = bool(problems or errors)
    total = sum(n for docs in now.values() for n in docs.values())
    print("check-doc-paths: FAILED" if failed else f"check-doc-paths: ok ({total} baselined miss(es); none above the baseline)")
    return 1 if failed else 0


def update(now: Counts, base: Counts, baseline_path: Path) -> int:
    first = not baseline_path.exists()
    grown = [(t, d) for t, docs in now.items() for d, n in docs.items() if n > base.get(t, {}).get(d, 0)]
    if grown and not first:
        names = ", ".join(f"{t} in {d}" for t, d in grown)
        print(f"check-doc-paths: refused: new or more frequent misses: {names}; fix them ({FIX})")
        return 1
    baseline_path.parent.mkdir(parents=True, exist_ok=True)
    data = {t: dict(sorted(docs.items())) for t, docs in sorted(now.items())}
    baseline_path.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")
    print(f"check-doc-paths: baseline written: {sum(n for docs in now.values() for n in docs.values())} miss(es)")
    return 0


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("mode", choices=["check", "update"])
    ap.add_argument("--today", type=datetime.date.fromisoformat, default=None, help="YYYY-MM-DD (tests)")
    ap.add_argument("--root", type=Path, default=ROOT)
    ap.add_argument("--baseline", type=Path, default=None)
    args = ap.parse_args(argv)
    baseline_path = args.baseline or args.root / "tools" / "doc-paths-baseline.json"
    now, where, problems = scan(args.root, args.today or datetime.date.today())
    base = load_baseline(baseline_path)
    if args.mode == "update":
        for text in problems:
            print(f"check-doc-paths: warning: {text}")
        return update(now, base, baseline_path)
    if not baseline_path.exists():
        print(f"check-doc-paths: FAIL no baseline {baseline_path}; run `tools/check-doc-paths.py update` once")
        return 1
    return check(now, base, where, problems)


if __name__ == "__main__":
    sys.exit(main())
