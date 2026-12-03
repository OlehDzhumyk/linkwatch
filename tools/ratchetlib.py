"""Shared core of the ratchet tools (task 0188): what pattern-ratchet.py and check-doc-paths.py
both need, and the one definition of "a test file". Standard library only."""
import argparse
import datetime
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
# Test code by file name. The same list as globs (the ast-grep rule files use globs; `*` matches `/`).
TEST_NAMES = ("tests.rs", "test_util.rs")
TEST_SUFFIX = "_tests.rs"
TEST_DIR = "tests"
TEST_GLOBS = ("**/tests.rs", "**/*_tests.rs", "**/tests/**", "**/test_util.rs")


def is_test_file(rel: str) -> bool:
    """A file under a `tests/` directory, or named `tests.rs`, `test_util.rs` or `*_tests.rs`."""
    p = Path(rel)
    return TEST_DIR in p.parts[:-1] or p.name in TEST_NAMES or p.name.endswith(TEST_SUFFIX)


def until_problem(until_text: str, today: datetime.date, expired: str):
    """Problem text of the `until` date of an exception mark, or None while the exception holds.
    `expired` is the text after "expired on <date>: "."""
    try:
        until = datetime.date.fromisoformat(until_text)
    except ValueError:
        return f"malformed exception: {until_text} is not a date"
    if until < today:
        return f"exception expired on {until}: {expired}"
    return None


def make_parser(doc: str, modes: list[str]) -> argparse.ArgumentParser:
    ap = argparse.ArgumentParser(description=doc.split("\n\n")[0])
    ap.add_argument("mode", choices=modes)
    ap.add_argument("--today", type=datetime.date.fromisoformat, default=None, help="YYYY-MM-DD (tests)")
    ap.add_argument("--root", type=Path, default=ROOT)
    return ap


def report(prog: str, problems: list[str], errors: list[str], ok: str) -> int:
    """Print the failures, then one verdict line; the exit code."""
    for text in problems + errors:
        print(f"{prog}: FAIL {text}")
    failed = bool(problems or errors)
    print(f"{prog}: FAILED" if failed else f"{prog}: {ok}")
    return 1 if failed else 0


def read_counts(path: Path) -> dict:
    return json.loads(path.read_text(encoding="utf-8")) if path.exists() else {}


def write_counts(path: Path, data: dict) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")
