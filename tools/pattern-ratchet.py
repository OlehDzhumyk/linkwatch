#!/usr/bin/env python3
"""Pattern ratchet: a repeated mistake in Rust code ends in a check that names the fix (task 0157).

A rule counts one pattern per file. The counts of today are in tools/pattern-baseline.json,
`{ "<rule id>": { "<path>": <count> } }`. A count may go down. It may not go up, and a file that
is not in the baseline may not appear. The message names the rule, the file, `+N` and the fix.

Rules (data in RULES below): id, regex, scope (`prod`, `test` or `all`), fix text.
  test-sleep  `thread::sleep` or `time::sleep` in test code
  test-wall-clock  `Instant::now()`, `SystemTime::now()` or `.elapsed()` in test code
  allow       `#[allow(` and `#![allow(` anywhere

Test code is: a file under a `tests/` directory, a file named `tests.rs`, `test_util.rs` or `*_tests.rs` (as in tools/size-ratchet.py),
a file that its parent includes with `#[cfg(test)] mod x;` (also `#[path = "..."]`; its own `mod y;` lines too),
and every item that follows a `#[cfg(test)]` line at column 0: up to the closing brace of the item,
or to its `;`. Prod code may follow it. An indented `#[cfg(test)]` (a method) starts no scope.
Comments, string literals (also raw and multi-line ones) and `use` lines are blanked before the match,
so prose that names a pattern is free. A `use` line adds the names it imports: after
`use tokio::time::{sleep, timeout};` a call `sleep(d)` is a hit of `test-sleep`.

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
import posixpath
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BASELINE = ROOT / "tools" / "pattern-baseline.json"
SKIP_DIRS = {"target", "node_modules", "dist", "__pycache__"}  # hidden directories are skipped too


class Rule:
    """`imports`: full paths of functions that a file may import by name; a call of that name is a hit too."""

    def __init__(self, rid: str, regex: str, scope: str, fix: str, imports: tuple[str, ...] = ()):
        self.id, self.regex, self.scope, self.fix, self.imports = rid, re.compile(regex), scope, fix, imports

    def pattern_for(self, bindings: list[tuple[str, str]]) -> re.Pattern:
        names = sorted({name for path, name in bindings if path in self.imports})
        if not names:
            return self.regex
        calls = "|".join(re.escape(n) for n in names)
        return re.compile(rf"{self.regex.pattern}|(?<![\w:.])(?<!\bfn )(?:{calls})\s*\(")


RULES = [
    Rule("test-sleep", r"\b(?:thread|time)::sleep\b", "test",
         "wait on an event or a channel, or use `tokio::time::pause` and `advance`; a sleep makes a slow, flaky test",
         imports=("std::thread::sleep", "tokio::time::sleep")),
    Rule("test-wall-clock", r"\b(?:Instant|SystemTime)::now\s*\(\s*\)|\.elapsed\s*\(\s*\)", "test",
         "count the work and assert the count, or run the work in a thread and wait a fixed time of 1000 times "
         "the linear time (the pattern in `src/support_report/redact/tests.rs`); a wall-clock assert fails on a busy host"),
    Rule("allow", r"#!?\[allow\(", "all",
         "fix the lint, or write `#[expect(<lint>, reason = \"...\")]` so the attribute fails when it is not needed"),
]
RULE_IDS = [r.id for r in RULES]
EXCEPTION_RE = re.compile(r"ratchet-allow\(([^)]*)\)")
EXCEPTION_FULL_RE = re.compile(r"ratchet-allow\(([A-Za-z0-9_-]+)\):\s*(\S.*?)\s+until\s+(\d{4}-\d{2}-\d{2})\b")
# What can hide code or fake it, in the order it starts: a comment, a string, a raw string, a char.
TOKEN_RE = re.compile(r"//|/\*|\"|'|(?<!\w)b?r#*\"")
CHAR_RE = re.compile(r"'(?:\\(?:x[0-9a-fA-F]{2}|u\{[0-9a-fA-F_]{1,6}\}|[^xu])|[^'\\\n])'")
USE_RE = re.compile(r"(?m)^[ \t]*(?:pub(?:\([^)]*\))?[ \t]+)?use[ \t]+([^;]*);")
USE_TOKEN_RE = re.compile(r"::|[A-Za-z_]\w*|[{},*]")
MOD_DECL_RE = re.compile(r"(?:pub(?:\([^)]*\))?\s+)?mod\s+([A-Za-z_]\w*)\s*;")
PATH_ATTR_RE = re.compile(r'#\[path\s*=\s*"([^"]+)"\]')
MOD_FILES = ("mod.rs", "lib.rs", "main.rs")  # a module directory is the directory of these files


def is_test_file(rel: str) -> bool:
    p = Path(rel)
    return "tests" in p.parts[:-1] or p.name in ("tests.rs", "test_util.rs") or p.name.endswith("_tests.rs")


def blank_span(text: str) -> str:
    return re.sub(r"[^\n]", " ", text)


def mask_text(text: str) -> str:
    """The text with the inside of comments, strings, raw strings and chars replaced by spaces.
    Line breaks stay, so a line number is the same before and after."""
    out, pos = [], 0
    while True:
        m = TOKEN_RE.search(text, pos)
        if not m:
            out.append(text[pos:])
            return "".join(out)
        out.append(text[pos:m.start()])
        i, tok = m.start(), m.group()
        if tok == "//":
            pos = text.find("\n", i)
            pos = len(text) if pos < 0 else pos
            out.append(blank_span(text[i:pos]))
        elif tok == "/*":
            pos, depth = i + 2, 1
            while pos < len(text) and depth:
                two = text[pos:pos + 2]
                depth += (two == "/*") - (two == "*/")
                pos += 2 if two in ("/*", "*/") else 1
            out.append(blank_span(text[i:pos]))
        elif tok == "'":
            ch = CHAR_RE.match(text, i)
            pos = ch.end() if ch else i + 1
            out.append("'" + blank_span(text[i + 1:pos - 1]) + "'" if ch else "'")
        elif tok == '"':
            end = i + 1
            while end < len(text) and text[end] != '"':
                end += 2 if text[end] == "\\" else 1
            out.append('"' + blank_span(text[i + 1:end]) + text[end:end + 1])
            pos = end + 1
        else:  # a raw string `r#"`: the closer is `"` with the same number of hashes
            closer = '"' + "#" * tok.count("#")
            end = text.find(closer, m.end())
            end = len(text) if end < 0 else end
            out.append(tok + blank_span(text[m.end():end]) + text[end:end + len(closer)])
            pos = end + len(closer)


class UseTree:
    """Parser of the tree of one `use` line, as tokens."""

    def __init__(self, text: str):
        self.toks, self.pos = USE_TOKEN_RE.findall(text), 0

    def peek(self) -> str:
        return self.toks[self.pos] if self.pos < len(self.toks) else ""

    def parse(self, prefix: list[str]) -> list[tuple[str, str]]:
        """(full path, bound name) of the names under `prefix`."""
        segs = list(prefix)
        while self.peek() not in ("", ",", "}"):
            tok = self.toks[self.pos]
            self.pos += 1
            if tok == "{":
                return self.group(segs)
            if tok == "as":
                alias = self.peek()
                self.pos += 1
                return [("::".join(segs), alias)]
            if tok == "*":
                return []
            if tok not in ("::", "self"):
                segs.append(tok)
        return [("::".join(segs), segs[-1])] if segs else []

    def group(self, segs: list[str]) -> list[tuple[str, str]]:
        out = []
        while self.peek() not in ("", "}"):
            out += self.parse(segs)
            if self.peek() == ",":
                self.pos += 1
        self.pos += 1
        return out


def use_bindings(masked: str) -> list[tuple[str, str]]:
    """(full path, bound name) of every name that a `use` line of the text brings in."""
    return [b for use in USE_RE.finditer(masked) for b in UseTree(use.group(1)).parse([])]


def blank_uses(masked: str) -> str:
    return USE_RE.sub(lambda m: blank_span(m.group()), masked)


def item_end(lines: list[str], start: int) -> int:
    """Index of the last line of the item that begins on `lines[start]`: its braces balance,
    or a `;` outside brackets ends it."""
    braces = nest = 0
    for k in range(start, len(lines)):
        for ch in lines[k]:
            if ch in "([":
                nest += 1
            elif ch in ")]":
                nest -= 1
            elif ch == "{":
                braces += 1
            elif ch == "}":
                braces -= 1
                if braces <= 0 and nest <= 0:
                    return k
            elif ch == ";" and braces == 0 and nest <= 0:
                return k
    return len(lines) - 1


def test_flags(lines: list[str]) -> list[bool]:
    """Per line: is it inside an item that a `#[cfg(test)]` at column 0 decorates (blanked lines)."""
    flags = [False] * len(lines)
    for i, line in enumerate(lines):
        if not line.startswith("#[cfg(test)]"):
            continue
        j = i + 1
        while j < len(lines) and (not lines[j].strip() or lines[j].lstrip().startswith("#[")):
            j += 1
        for k in range(i, item_end(lines, min(j, len(lines) - 1)) + 1):
            flags[k] = True
    return flags


class Source:
    """One Rust file: its lines raw, blanked (structure) and blanked without `use` lines (rule match)."""

    def __init__(self, rel: str, text: str):
        self.rel = rel
        self.raw = text.split("\n")
        masked = mask_text(text)
        self.struct = masked.split("\n")
        self.code = blank_uses(masked).split("\n")
        self.bindings = use_bindings(masked)

    def mod_files(self):
        """(cfg(test)?, candidate files) of each `mod x;` line at column 0."""
        here = posixpath.dirname(self.rel)
        base = here if posixpath.basename(self.rel) in MOD_FILES else posixpath.join(here, Path(self.rel).stem)
        attrs: list[int] = []
        for n, line in enumerate(self.struct):
            decl = MOD_DECL_RE.match(line)
            if decl:
                lines = [self.raw[k] for k in attrs]
                path = next((m.group(1) for t in lines if (m := PATH_ATTR_RE.search(t))), None)
                files = [path] if path else [f"{decl.group(1)}.rs", f"{decl.group(1)}/mod.rs"]
                names = [posixpath.normpath(posixpath.join(here if path else base, f)) for f in files]
                yield any(self.struct[k].startswith("#[cfg(test)]") for k in attrs), names
            if line.startswith("#["):
                attrs.append(n)
            elif line.strip() or decl:
                attrs = []


def included_test_files(sources: dict[str, Source]) -> set[str]:
    """Files that a parent includes with `#[cfg(test)] mod x;`, and the files those include."""
    found = {n for src in sources.values() for is_test, names in src.mod_files() if is_test
             for n in names if n in sources}
    todo = sorted(found)
    while todo:
        for _, names in sources[todo.pop()].mod_files():
            new = [n for n in names if n in sources and n not in found]
            found.update(new)
            todo += new
    return found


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
    sources = {path.relative_to(root).as_posix(): Source(path.relative_to(root).as_posix(),
                                                         path.read_text(encoding="utf-8", errors="replace"))
               for path in rust_files(root)}
    included = included_test_files(sources)
    for rel, src in sources.items():
        whole_file_is_test = is_test_file(rel) or rel in included
        flags = test_flags(src.struct)
        patterns = {rule.id: rule.pattern_for(src.bindings) for rule in RULES}
        for n, raw in enumerate(src.raw):
            excused, bad = exceptions_of(raw, today)
            problems += [f"{rel}:{n + 1}: {text}" for text in bad]
            in_test = whole_file_is_test or flags[n]
            for rule in RULES:
                if rule.id in excused or rule.scope == ("prod" if in_test else "test"):
                    continue
                hits = len(patterns[rule.id].findall(src.code[n]))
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
