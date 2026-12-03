#!/usr/bin/env python3
"""Self-test for tools/check-doc-paths.py. Run: python3 tools/test_check_doc_paths.py.
It builds temporary trees (`--root`); it never reads the repository it runs in."""
import importlib.util
import io
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path

SPEC = importlib.util.spec_from_file_location("check_doc_paths", Path(__file__).resolve().parent / "check-doc-paths.py")
CHECK = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(CHECK)
TODAY = "2026-12-02"
FIX = "update the path, or delete the line"
EXISTING = ("src/real.rs", "crates/lw-x/src/lib.rs", "tools/real.py", "docs/real.md")


class Tree:
    """A temporary tree: the files in EXISTING, and the docs a test writes."""

    def __init__(self, test: unittest.TestCase):
        self.tmp = tempfile.TemporaryDirectory()
        test.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        for path in EXISTING:
            self.put(path, "x\n")

    def put(self, path: str, text: str):
        f = self.root / path
        f.parent.mkdir(parents=True, exist_ok=True)
        f.write_text(text, encoding="utf-8")

    def run(self, mode="check", *extra, today=TODAY):
        out = io.StringIO()
        with redirect_stdout(out), redirect_stderr(out):
            code = CHECK.main([mode, "--root", str(self.root), "--today", today, *extra])
        return code, out.getvalue()


def check_doc(test, text: str, path="docs/GUIDE.md", today=TODAY):
    """Run `check` on a tree with one doc."""
    tree = Tree(test)
    tree.put(path, text)
    return tree.run(today=today)


class TokenTable(unittest.TestCase):
    # (name, doc text, must fail, text the output must have)
    CASES = [
        ("existing file passes", "See `src/real.rs` here.\n", False, ""),
        ("existing directory passes", "See `crates/lw-x/src/` here.\n", False, ""),
        ("missing file fails", "See `src/old_module.rs` here.\n", True, "`src/old_module.rs`"),
        ("each prefix is checked", "`crates/a.rs` `tools/a.py` `scripts/a.sh` `docs/a.md` `.claude/a.md` `.github/a.yml`\n", True,
         "`.github/a.yml`"),
        ("a choice of existing paths passes", "See `crates/lw-x/src/{lib.rs,}` and `src/{real.rs,}`.\n", False, ""),
        ("a choice with one missing path fails", "See `src/{real.rs,old_module.rs}` here.\n", True, "`src/old_module.rs`"),
        ("a nested choice is expanded", "See `src/{real,old_a}.{rs,txt}` here.\n", True, "`src/real.txt`"),
        ("a glob is skipped", "All `src/*.rs` files.\n", False, ""),
        ("a placeholder is skipped", "The file `src/<name>.rs` and `docs/adr/NNNN-<slug>.md`.\n", False, ""),
        ("a token with a space is skipped", "Run `tools/old_tool.py check` now.\n", False, ""),
        ("a token with another start is skipped", "Use `cargo/old.rs` or `old/src/a.rs`.\n", False, ""),
        ("a path in plain text is skipped", "See src/old_module.rs here.\n", False, ""),
        ("a fenced block is skipped", "```\n`src/old_module.rs`\n```\n", False, ""),
        ("text after a fenced block is read", "```\nx\n```\n`src/old_module.rs`\n", True, "docs/GUIDE.md:4:"),
        ("the line number is named", "one\ntwo\n`src/old_module.rs`\n", True, "docs/GUIDE.md:3:"),
        ("two misses on one line", "`src/a.rs` and `src/b.rs`\n", True, "`src/b.rs`"),
        ("the fix text is printed", "`src/old_module.rs`\n", True, FIX),
    ]

    def test_cases(self):
        for name, text, must_fail, needle in self.CASES:
            with self.subTest(name):
                code, out = check_doc(self, text)
                self.assertEqual(code, 1 if must_fail else 0, out)
                self.assertIn(needle, out)


class Scope(unittest.TestCase):
    # (name, doc path, must fail)
    CASES = [
        ("AGENTS.md is read", "AGENTS.md", True),
        ("docs/*.md is read", "docs/GUIDE.md", True),
        ("docs/process/*.md is read", "docs/process/guide.md", True),
        ("an ADR is history", "docs/adr/0001-x.md", False),
        ("a task file is history", "tasks/0001-x.md", False),
        ("a deeper docs folder is not read", "docs/other/guide.md", False),
        ("another top file is not read", "README.md", False),
        ("a file that is not Markdown is not read", "docs/notes.txt", False),
    ]

    def test_cases(self):
        for name, path, must_fail in self.CASES:
            with self.subTest(name):
                code, out = check_doc(self, "`src/old_module.rs`\n", path=path)
                self.assertEqual(code, 1 if must_fail else 0, out)


class Misses(unittest.TestCase):
    def test_a_miss_is_named_with_doc_line_and_fix(self):
        code, out = check_doc(self, "one\n`src/old_module.rs`\n")
        self.assertEqual(code, 1, out)
        self.assertIn(f"docs/GUIDE.md:2: `src/old_module.rs` does not exist. Fix: {FIX}.", out)

    def test_every_use_of_a_miss_is_named(self):
        code, out = check_doc(self, "`src/old_module.rs`\n`src/old_module.rs`\n")
        self.assertEqual(code, 1, out)
        self.assertIn("docs/GUIDE.md:1:", out)
        self.assertIn("docs/GUIDE.md:2:", out)

    def test_a_clean_tree_passes(self):
        self.assertEqual(check_doc(self, "`src/real.rs`\n")[0], 0)


class Exceptions(unittest.TestCase):
    MISS = "`scripts/deploy.sh` is planned. "

    def test_cases(self):
        # (name, comment on the line, today, must fail, text the output must have)
        cases = [
            ("valid exception", "<!-- doc-path-allow: the script is not written yet until 2026-12-31 -->", TODAY, False, ""),
            ("the last day counts", "<!-- doc-path-allow: not written yet until 2026-12-02 -->", TODAY, False, ""),
            ("expired exception", "<!-- doc-path-allow: not written yet until 2026-12-01 -->", TODAY, True, "expired on 2026-12-01"),
            ("an exception fails the day after its date",
             "<!-- doc-path-allow: not written yet until 2026-12-02 -->", "2026-12-03", True, "expired"),
            ("no reason", "<!-- doc-path-allow: until 2026-12-31 -->", TODAY, True, "malformed"),
            ("no date", "<!-- doc-path-allow: not written yet -->", TODAY, True, "malformed"),
            ("a date that does not exist", "<!-- doc-path-allow: not written yet until 2026-13-45 -->", TODAY, True, "not a date"),
        ]
        for name, comment, today, must_fail, needle in cases:
            with self.subTest(name):
                code, out = check_doc(self, f"{self.MISS}{comment}\n", today=today)
                self.assertEqual(code, 1 if must_fail else 0, out)
                self.assertIn(needle, out)
                if must_fail:
                    self.assertIn("docs/GUIDE.md:1:", out)

    def test_an_exception_excuses_only_its_own_line(self):
        text = f"{self.MISS}<!-- doc-path-allow: not written yet until 2026-12-31 -->\n`scripts/other.sh`\n"
        code, out = check_doc(self, text)
        self.assertEqual(code, 1, out)
        self.assertIn("docs/GUIDE.md:2: `scripts/other.sh`", out)
        self.assertNotIn("docs/GUIDE.md:1:", out)

    def test_the_word_in_plain_backticks_is_not_a_mark(self):
        code, out = check_doc(self, "Write `doc-path-allow` on the line.\n")
        self.assertEqual(code, 0, out)


if __name__ == "__main__":
    unittest.main()
