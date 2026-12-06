#!/usr/bin/env python3
"""The pre-merge gates of merge.sh (tasks 0277 and its review). Run with python3 -I.

  gates.py BRANCH [--owns BRIEF] [--allow-test-removal] [--allow-baseline-raise]
           [--allow-config-change]

Compares BRANCH with its merge base with master. Exit 1 when a gate stops; each stop prints why.
  - ownership (with --owns): every changed path matches a backticked glob of the brief's
    "Files you own:" line and its indented lines (CHANGELOG.md and tasks/*.md always may).
  - removed tests: more #[test] lines removed than added in *.rs, or a deleted test file.
  - baselines: a ratchet baseline (*baseline*.json|toml, *budget*.json) may only shrink: a number
    that grows, a new key, or a number turned into a string or a table stops; so do a deleted,
    renamed or symlinked baseline, a parse error and a value that is not a number, a string, a
    date, a table or an array.
  - config: any change to a linter or compiler config file; a change to the lints tables of a
    Cargo.toml (also [package.metadata.cargo-machete], [workspace.metadata.cargo-machete]). A new
    Cargo.toml with no lints, or only `[lints] workspace = true`, passes; a deleted one passes
    (the whole crate goes).
Rename detection is off: a rename is a delete of the old path and an add of the new one, so every
gate sees both paths. Diffs ignore user color, external diff and textconv config.
Paths are read with -z, so spaces and non-ASCII names are exact.
Standard library and git only (tomllib: Python 3.11 or later).
"""

from __future__ import annotations

import datetime
import fnmatch
import json
import math
import os
import re
import subprocess
import sys
import tomllib
from dataclasses import dataclass
from typing import Any

ZERO = "0" * 40
BASELINE = re.compile(r"(^|/)[^/]*baseline[^/]*\.(json|toml)$|(^|/)[^/]*budget[^/]*\.json$")
CONFIG = re.compile(
    r"(^|/)\.?clippy\.toml$|(^|/)\.?rustfmt\.toml$|(^|/)rust-toolchain(\.toml)?$"
    r"|(^|/)\.cargo/config(\.toml)?$|(^|/)deny\.toml$|(^|/)[._]?typos\.toml$"
    r"|(^|/)\.agent-kit\.toml$|(^|/)tsconfig[^/]*\.json$|(^|/)\.?eslint[^/]*$"
    r"|(^|/)\.?ruff\.toml$|(^|/)\.?shellcheckrc$|(^|/)\.config/nextest\.toml$"
)
CARGO = re.compile(r"(^|/)Cargo\.toml$")
TEST_FILE = re.compile(
    r"(^|/)tests?/|(^|/)tests?\.rs$|_tests?\.rs$|\.test\.[jt]sx?$|\.test\.sh$|(^|/)test_[^/]*\.py$|_test\.py$"
)
TEST_ATTR = re.compile(rb"^[-+][ \t]*#\[(test|tokio::test)")
ALWAYS_OWNED = ("CHANGELOG.md", "tasks/*.md")
REGULAR = ("100644", "100755")
# User git config (color.ui, diff.external, a textconv driver) must not change what a gate reads.
DIFF = ("diff", "--no-color", "--no-ext-diff", "--no-textconv", "--no-renames")
MISSING = object()


class Shape(Exception):
    """A file the gate cannot read safely: it stops (fail closed)."""


@dataclass(frozen=True)
class Change:
    """One path of `git diff --raw --no-renames`."""

    old_mode: str
    new_mode: str
    old_sha: str
    new_sha: str
    status: str
    path: str


def git(*args: str) -> bytes:
    return subprocess.run(
        ["git", "-c", "core.quotePath=false", *args], check=True, capture_output=True
    ).stdout


def changes(base: str, branch: str) -> list[Change]:
    out = git(*DIFF, "--raw", "--no-abbrev", "-z", base, branch, "--").split(b"\0")
    result = []
    for i in range(0, len(out) - 1, 2):
        meta = out[i].decode().lstrip(":").split()
        path = os.fsdecode(out[i + 1])
        result.append(Change(meta[0], meta[1], meta[2], meta[3], meta[4], path))
    return result


def blob(sha: str) -> bytes | None:
    return None if sha == ZERO else git("cat-file", "blob", sha)


def owned_globs(brief: str) -> list[str]:
    """The backticked items of the "Files you own:" line and of the indented lines below it."""
    lines: list[str] = []
    with open(brief, encoding="utf-8") as f:
        for line in f:
            if "Files you own:" in line or "You may edit:" in line:
                lines.append(line)
            elif lines and re.match(r"^[ \t]+\S", line):
                lines.append(line)
            elif lines:
                break
    return re.findall(r"`([^`]*)`", "".join(lines))


def check_ownership(brief: str, paths: list[str]) -> list[str]:
    if not os.path.isfile(brief):
        return [f"brief file not found: {brief}"]
    globs = owned_globs(brief)
    if not globs:
        return [f"no paths in backticks after 'Files you own:' in {brief}"]
    pats = [*globs, *ALWAYS_OWNED]
    outside = [
        p for p in paths
        if not any(fnmatch.fnmatchcase(p, g) or fnmatch.fnmatchcase(p, g + "/*") for g in pats)
    ]
    if outside:
        return [f"files outside 'Files you own' ({brief}): " + ", ".join(outside)]
    print("== ownership: every changed file is in the brief", flush=True)
    return []


def check_removed_tests(base: str, branch: str, chs: list[Change]) -> list[str]:
    diff = git(*DIFF, base, branch, "--", "*.rs").splitlines()
    removed = sum(1 for ln in diff if TEST_ATTR.match(ln) and ln.startswith(b"-"))
    added = sum(1 for ln in diff if TEST_ATTR.match(ln) and ln.startswith(b"+"))
    gone = [c.path for c in chs if c.status == "D" and TEST_FILE.search(c.path)]
    if removed > added or gone:
        return [
            f"removes {removed} test attributes and adds {added}; deleted test files: "
            + (", ".join(gone) or "none")
            + ". Rerun with --allow-test-removal only if the owner agrees"
        ]
    return []


def parse(path: str, data: bytes) -> Any:
    try:
        text = data.decode("utf-8")
        if path.endswith(".json"):
            return json.loads(text, object_pairs_hook=_no_duplicates, parse_constant=_no_constant)
        return tomllib.loads(text)
    except (UnicodeDecodeError, ValueError, tomllib.TOMLDecodeError) as e:
        raise Shape(f"{path}: cannot parse ({e})") from e


def _no_duplicates(pairs: list[tuple[str, Any]]) -> dict[str, Any]:
    keys = [k for k, _ in pairs]
    if len(keys) != len(set(keys)):
        raise ValueError("a key repeats")
    return dict(pairs)


def _no_constant(name: str) -> Any:
    raise ValueError(f"{name} is not a number")


def numbers(value: Any, key: tuple[str, ...] = ()) -> dict[tuple[str, ...], float]:
    """Every number of a parsed baseline by its key path. Strings and dates are skipped."""
    if isinstance(value, dict):
        out: dict[tuple[str, ...], float] = {}
        for k, v in value.items():
            out.update(numbers(v, (*key, str(k))))
        return out
    if isinstance(value, list):
        out = {}
        for i, v in enumerate(value):
            out.update(numbers(v, (*key, f"[{i}]")))
        return out
    if isinstance(value, bool):
        raise Shape(f"{'.'.join(key)}: a boolean in a baseline")
    if isinstance(value, (int, float)):
        if isinstance(value, float) and not math.isfinite(value):
            raise Shape(f"{'.'.join(key)}: not a finite number")
        return {key: value}
    if isinstance(value, (str, datetime.date, datetime.time)):
        return {}
    raise Shape(f"{'.'.join(key)}: unknown value type {type(value).__name__}")


def baseline_raises(c: Change) -> list[str]:
    if c.status == "D":
        return [f"{c.path}: deleted or renamed"]
    if c.new_mode not in REGULAR:
        return [f"{c.path}: not a regular file (mode {c.new_mode})"]
    if c.old_mode not in (*REGULAR, "000000"):
        raise Shape(f"{c.path}: was not a regular file (mode {c.old_mode})")
    old_data = blob(c.old_sha)
    old = numbers(parse(c.path, old_data)) if old_data is not None else {}
    new_doc = parse(c.path, blob(c.new_sha) or b"")
    new = numbers(new_doc)
    out = [
        f"{c.path}: {'.'.join(k)} ({old[k]} -> a {type(at(new_doc, k)).__name__})"
        for k in old
        if k not in new and at(new_doc, k) is not MISSING
    ]
    for k, v in new.items():
        name = ".".join(k)
        if k not in old:
            out.append(f"{c.path}: {name} (new: {v})")
        elif v > old[k]:
            out.append(f"{c.path}: {name} ({old[k]} -> {v})")
    return out


def at(doc: Any, key: tuple[str, ...]) -> Any:
    """The value at a key path of numbers(), or MISSING when the path is gone."""
    for part in key:
        if isinstance(doc, dict) and part in doc:
            doc = doc[part]
        elif isinstance(doc, list) and part.startswith("[") and part[1:-1].isdigit():
            i = int(part[1:-1])
            if i >= len(doc):
                return MISSING
            doc = doc[i]
        else:
            return MISSING
    return doc


def check_baselines(chs: list[Change]) -> list[str]:
    raised: list[str] = []
    for c in chs:
        if BASELINE.search(c.path):
            try:
                raised += baseline_raises(c)
            except Shape as e:
                raised.append(str(e))
    if not raised:
        return []
    return [
        "raises a ratchet baseline (it may only shrink; a pure move needs the flag too):\n  "
        + "\n  ".join(raised)
        + "\nRerun with --allow-baseline-raise only if the owner agrees"
    ]


def lints(doc: dict[str, Any]) -> dict[str, Any]:
    """The lint settings of a parsed Cargo.toml, in any TOML syntax."""
    ws = doc.get("workspace", {})
    pkg = doc.get("package", {})
    meta = pkg.get("metadata", {}) if isinstance(pkg, dict) else None
    wmeta = ws.get("metadata", {}) if isinstance(ws, dict) else None
    if not (
        isinstance(ws, dict) and isinstance(pkg, dict)
        and isinstance(meta, dict) and isinstance(wmeta, dict)
    ):
        raise Shape("[workspace], [package] or a [*.metadata] is not a table")
    found = {
        "lints": doc.get("lints"),
        "workspace.lints": ws.get("lints"),
        "package.metadata.cargo-machete": meta.get("cargo-machete"),
        "workspace.metadata.cargo-machete": wmeta.get("cargo-machete"),
    }
    return {k: v for k, v in found.items() if v is not None}


def cargo_lints_changed(c: Change) -> str | None:
    if c.status == "D":
        return None
    if c.new_mode not in REGULAR or c.old_mode not in (*REGULAR, "000000"):
        return f"{c.path}: not a regular file"
    try:
        new = lints(parse(c.path, blob(c.new_sha) or b""))
        old_data = blob(c.old_sha)
        if old_data is None:
            ok = new in ({}, {"lints": {"workspace": True}})
            return None if ok else f"{c.path}: a new Cargo.toml with its own lints"
        old = lints(parse(c.path, old_data))
    except Shape as e:
        return f"{c.path}: {e}"
    return None if old == new else f"{c.path}: lints tables"


def check_config(chs: list[Change]) -> list[str]:
    found = [f"{c.path} ({c.status})" for c in chs if CONFIG.search(c.path)]
    found += [m for c in chs if CARGO.search(c.path) and (m := cargo_lints_changed(c))]
    if not found:
        return []
    return [
        "changes linter or compiler config:\n  " + "\n  ".join(found)
        + "\nRerun with --allow-config-change only if the owner agrees"
    ]


def main(argv: list[str]) -> int:
    if not argv or argv[0].startswith("-"):
        print(__doc__, file=sys.stderr)
        return 2
    branch, rest = argv[0], argv[1:]
    owns = rest[rest.index("--owns") + 1] if "--owns" in rest else None
    base = git("merge-base", "master", branch).decode().strip()
    chs = changes(base, branch)
    stops: list[str] = []
    if owns is not None:
        stops += check_ownership(owns, sorted({c.path for c in chs}))
    else:
        print("== ownership not checked (no --owns): compare the list with the brief", flush=True)
    if "--allow-test-removal" not in rest:
        stops += check_removed_tests(base, branch, chs)
    if "--allow-baseline-raise" not in rest:
        stops += check_baselines(chs)
    if "--allow-config-change" not in rest:
        stops += check_config(chs)
    for s in stops:
        print(f"merge-agent: {branch} {s}", file=sys.stderr)
    return 1 if stops else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
