#!/usr/bin/env python3
"""Doc path ratchet: a doc that names a repo path that does not exist ends in a check (task 0177).

A move or a delete leaves old paths in prose, and no type or test sees them. This check reads
`AGENTS.md`, `docs/*.md` and `docs/process/*.md`. ADRs (`docs/adr/`) and task files are history
and are not read. Fenced code blocks are skipped. In the rest, every backticked token that
starts with `src/`, `crates/`, `tools/`, `scripts/`, `docs/`, `.claude/` or `.github/` must
exist, unless it holds `<`, `*` or a space (a placeholder, a glob, a command). A choice
`src/{a.rs,b/}` stands for `src/a.rs` and `src/b/`: each one must exist, and the message names
the one that is missing.

A miss ends in a check. There is no baseline: fix the path, or mark the line (below). The
message names the doc, the line, the token and the fix.

Inline exception, on the line of the token (a deliberate miss, such as a file that is not written yet):
  <!-- doc-path-allow: <reason> until YYYY-MM-DD -->
The tokens of that line are not counted up to and including that date. After it, `check` fails
with the doc and the line. A malformed exception (no reason, no date, not a date) fails too.

Usage:
  tools/check-doc-paths.py check [--today YYYY-MM-DD]   CI: fail on a miss
It takes `--root DIR` (the self-test uses it). Self-test: python3 tools/test_check_doc_paths.py.
Standard library only.
"""
import datetime
import re
import sys
from pathlib import Path

import ratchetlib
PREFIXES = ("src/", "crates/", "tools/", "scripts/", "docs/", ".claude/", ".github/")
SKIPPED_CHARS = ("<", "*", " ")  # a placeholder, a glob, a command: not one path
FIX = "update the path, or delete the line"
TOKEN_RE = re.compile(r"`([^`\n]+)`")
FENCE_STARTS = ("```", "~~~")
MARK_RE = re.compile(r"<!--\s*doc-path-allow\b")
MARK_FULL_RE = re.compile(r"<!--\s*doc-path-allow:\s*(\S.*?)\s+until\s+(\d{4}-\d{2}-\d{2})\s*-->")

BRACE_RE = re.compile(r"\{([^{}]*)\}")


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
    late = ratchetlib.until_problem(full.group(2), today, "fix the path or renew the exception with a new reason")
    return (False, late) if late else (True, None)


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
    """(misses [(doc, line number, token)], problems [text]) of the docs under `root`."""
    misses: list[tuple[str, int, str]] = []
    problems: list[str] = []
    for path in doc_files(root):
        rel = path.relative_to(root).as_posix()
        lines = path.read_text(encoding="utf-8", errors="replace").splitlines()
        marks = {}
        for n, line in enumerate(lines, 1):
            marks[n], problem = exception_of(line, today)
            if problem:
                problems.append(f"{rel}:{n}: {problem}")
        misses += [(rel, n, token) for n, _line, token in tokens_of(lines)
                   if not marks[n] and not (root / token).exists()]
    return misses, problems


def main(argv=None) -> int:
    args = ratchetlib.make_parser(__doc__, ["check"]).parse_args(argv)
    misses, problems = scan(args.root, args.today or datetime.date.today())
    errors = [f"{rel}:{n}: `{token}` does not exist. Fix: {FIX}." for rel, n, token in misses]
    return ratchetlib.report("check-doc-paths", problems, errors, "ok (every named path exists)")


if __name__ == "__main__":
    sys.exit(main())
