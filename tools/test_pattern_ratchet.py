#!/usr/bin/env python3
"""Self-test for tools/pattern-ratchet.py. Run: python3 tools/test_pattern_ratchet.py.
It builds temporary source trees (`--root`); it never reads the repository it runs in."""
import importlib.util
import io
import json
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path

SPEC = importlib.util.spec_from_file_location("pattern_ratchet", Path(__file__).resolve().parent / "pattern-ratchet.py")
RATCHET = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(RATCHET)
TODAY = "2026-12-02"
PROD = "src/a.rs"
IN_TESTS_DIR = "src/web/tests/a.rs"
TAIL = "fn f() {}\n\n#[cfg(test)]\nmod tests {\n    fn t() { %s }\n}\n"


class Tree:
    """A temporary source tree with a baseline made by `update` on the first version."""

    def __init__(self, test: unittest.TestCase):
        self.tmp = tempfile.TemporaryDirectory()
        test.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)

    def write(self, files: dict[str, str]):
        for old in self.root.rglob("*.rs"):
            old.unlink()
        for path, text in files.items():
            f = self.root / path
            f.parent.mkdir(parents=True, exist_ok=True)
            f.write_text(text, encoding="utf-8")

    def run(self, mode, *extra, today=TODAY):
        out = io.StringIO()
        with redirect_stdout(out), redirect_stderr(out):
            code = RATCHET.main([mode, "--root", str(self.root), "--today", today, *extra])
        return code, out.getvalue()

    def baseline(self):
        return json.loads((self.root / "tools" / "pattern-baseline.json").read_text(encoding="utf-8"))


def ratchet(test, before: dict[str, str], after: dict[str, str], today=TODAY):
    tree = Tree(test)
    tree.write(before)
    code, out = tree.run("update")
    test.assertEqual(code, 0, out)
    tree.write(after)
    return tree.run("check", today=today)


class RuleTables(unittest.TestCase):
    # (name, rule, file, text before, text after, must fail)
    CASES = [
        ("unwrap up", "unwrap", PROD, "fn f() {}\n", "fn f() { x.unwrap(); }\n", True),
        ("unwrap up in an existing file", "unwrap", PROD, "fn f() { x.unwrap(); }\n", "fn f() { x.unwrap(); y.unwrap(); }\n", True),
        ("unwrap down", "unwrap", PROD, "fn f() { x.unwrap(); y.unwrap(); }\n", "fn f() { x.unwrap(); }\n", False),
        ("unwrap gone", "unwrap", PROD, "fn f() { x.unwrap(); }\n", "fn f() {}\n", False),
        ("unwrap same", "unwrap", PROD, "fn f() { x.unwrap(); }\n", "fn f() { x.unwrap(); }\n", False),
        ("unwrap_or is another call", "unwrap", PROD, "fn f() {}\n", "fn f() { x.unwrap_or(1); x.unwrap_err(); }\n", False),
        ("unwrap in a comment", "unwrap", PROD, "fn f() {}\n", "/// Never `x.unwrap()`.\nfn f() {} // y.unwrap()\n", False),
        ("unwrap in a string", "unwrap", PROD, "fn f() {}\n", 'fn f() { let s = "a.unwrap()"; }\n', False),
        ("sleep up (std)", "test-sleep", IN_TESTS_DIR, "fn t() {}\n", "fn t() { std::thread::sleep(d); }\n", True),
        ("sleep up (tokio)", "test-sleep", IN_TESTS_DIR, "fn t() {}\n", "async fn t() { tokio::time::sleep(d).await; }\n", True),
        ("sleep up (use thread)", "test-sleep", IN_TESTS_DIR, "fn t() {}\n", "fn t() { thread::sleep(d); }\n", True),
        ("sleep down", "test-sleep", IN_TESTS_DIR, "fn t() { thread::sleep(d); thread::sleep(d); }\n", "fn t() { thread::sleep(d); }\n", False),
        ("sleep in prod is allowed", "test-sleep", PROD, "fn f() {}\n", "fn f() { std::thread::sleep(d); }\n", False),
        ("allow up", "allow", PROD, "fn f() {}\n", "#[allow(dead_code)]\nfn f() {}\n", True),
        ("inner allow up", "allow", PROD, "fn f() {}\n", "#![allow(dead_code)]\nfn f() {}\n", True),
        ("allow up in a test file", "allow", IN_TESTS_DIR, "fn t() {}\n", "#[allow(dead_code)]\nfn t() {}\n", True),
        ("allow down", "allow", PROD, "#[allow(a)]\n#[allow(b)]\nfn f() {}\n", "#[allow(a)]\nfn f() {}\n", False),
        ("expect is the fix", "allow", PROD, "fn f() {}\n", '#[expect(dead_code, reason = "x")]\nfn f() {}\n', False),
        ("unsafe up", "unsafe", PROD, "fn f() {}\n", "fn f() { unsafe { g() } }\n", True),
        ("unsafe fn up", "unsafe", PROD, "fn f() {}\n", "unsafe fn g() {}\n", True),
        ("unsafe up in a test", "unsafe", IN_TESTS_DIR, "fn t() {}\n", "fn t() { unsafe { g() } }\n", True),
        ("unsafe_code is not unsafe", "unsafe", PROD, "fn f() {}\n", "#![forbid(unsafe_code)]\nfn f() {}\n", False),
        ("unsafe in a comment or a string", "unsafe", PROD, "fn f() {}\n", '//! no unsafe code\nfn f() { let s = "unsafe"; }\n', False),
    ]

    def test_tables(self):
        for name, rule, path, before, after, must_fail in self.CASES:
            with self.subTest(name):
                code, out = ratchet(self, {path: before}, {path: after})
                self.assertEqual(code, 1 if must_fail else 0, out)
                if must_fail:
                    self.assertIn(f"FAIL {rule}: {path} +1", out)
                    self.assertIn("Fix: ", out)
                    self.assertEqual(out.count("FAIL "), 1, out)

    def test_fix_text_names_the_replacement(self):
        needles = {"unwrap": "`?`", "test-sleep": "tokio::time::pause", "allow": "#[expect(", "unsafe": "forbid(unsafe_code)"}
        for name, rule, path, before, after, must_fail in self.CASES:
            if must_fail and rule in needles:
                with self.subTest(name):
                    _, out = ratchet(self, {path: before}, {path: after})
                    self.assertIn(needles.pop(rule), out)

    def test_new_file_fails(self):
        for rule, text in [("unwrap", "fn f() { x.unwrap(); }\n"), ("allow", "#[allow(x)]\nfn f() {}\n"), ("unsafe", "unsafe fn f() {}\n")]:
            with self.subTest(rule):
                code, out = ratchet(self, {PROD: "fn f() {}\n"}, {PROD: "fn f() {}\n", "src/new.rs": text})
                self.assertEqual(code, 1, out)
                self.assertIn(f"{rule}: src/new.rs +1 (now 1, not in the baseline", out)

    def test_new_file_without_a_hit_passes(self):
        code, out = ratchet(self, {PROD: "fn f() {}\n"}, {PROD: "fn f() {}\n", "src/new.rs": "fn g() {}\n"})
        self.assertEqual(code, 0, out)

    def test_other_file_may_not_use_the_room_of_a_shrunk_one(self):
        code, out = ratchet(self, {"src/a.rs": "fn f() { x.unwrap(); }\n", "src/b.rs": "fn g() {}\n"},
                            {"src/a.rs": "fn f() {}\n", "src/b.rs": "fn g() { x.unwrap(); }\n"})
        self.assertEqual(code, 1, out)
        self.assertIn("unwrap: src/b.rs +1", out)

    def test_shrink_is_reported_not_failed(self):
        code, out = ratchet(self, {PROD: "fn f() { x.unwrap(); }\n"}, {PROD: "fn f() {}\n"})
        self.assertEqual(code, 0, out)
        self.assertIn("update", out)


class Scope(unittest.TestCase):
    def check_one(self, path, text, rule_hit: str | None):
        """`text` goes into `path` after a clean first version; rule_hit is the rule that must fail, or None."""
        code, out = ratchet(self, {path: "fn f() {}\n"}, {path: text})
        if rule_hit is None:
            self.assertEqual(code, 0, out)
        else:
            self.assertEqual(code, 1, out)
            self.assertIn(f"FAIL {rule_hit}: {path}", out)

    def test_unwrap_scope(self):
        hit = "fn f() { x.unwrap(); }\n"
        cases = [
            ("prod before the test module", PROD, hit + "\n#[cfg(test)]\nmod tests {}\n", "unwrap"),
            ("in the #[cfg(test)] tail", PROD, TAIL % "x.unwrap();", None),
            ("tail with other attributes", PROD, "fn f() {}\n#[cfg(test)]\n#[allow_attr_free]\nmod tests { fn t() { x.unwrap(); } }\n", None),
            ("in tests/ dir", IN_TESTS_DIR, hit, None),
            ("in a top-level tests/ dir", "tests/it.rs", hit, None),
            ("in tests.rs", "src/run/tests.rs", hit, None),
            ("in *_tests.rs", "src/run/session_tests.rs", hit, None),
            ("in test_util.rs", "src/web/test_util.rs", hit, None),
            ("a name that only ends in tests", "src/contests.rs", hit, "unwrap"),
            ("a dir that only ends in tests", "src/contests/a.rs", hit, "unwrap"),
            ("an indented #[cfg(test)] is no tail", PROD, "impl A {\n    #[cfg(test)]\n    fn new() {}\n}\nfn f() { x.unwrap(); }\n", "unwrap"),
            ("an out-of-line test module is no tail", PROD, "#[cfg(test)]\nmod tests;\n" + hit, "unwrap"),
            ("an out-of-line test module with attributes", PROD, "#[cfg(test)]\n#[path = \"x.rs\"]\nmod tests;\n" + hit, "unwrap"),
        ]
        for name, path, text, rule in cases:
            with self.subTest(name):
                self.check_one(path, text, rule)

    def test_sleep_scope(self):
        sleep = "fn t() { std::thread::sleep(d); }\n"
        cases = [
            ("in the #[cfg(test)] tail", PROD, "fn f() {}\n#[cfg(test)]\nmod tests {\n    " + sleep + "}\n", "test-sleep"),
            ("in tests/ dir", IN_TESTS_DIR, sleep, "test-sleep"),
            ("in tests.rs", "src/run/tests.rs", sleep, "test-sleep"),
            ("in *_tests.rs", "src/run/a_tests.rs", sleep, "test-sleep"),
            ("in prod before the test module", PROD, sleep + "#[cfg(test)]\nmod tests {}\n", None),
            ("in prod, out-of-line test module before it", PROD, "#[cfg(test)]\nmod tests;\n" + sleep, None),
        ]
        for name, path, text, rule in cases:
            with self.subTest(name):
                self.check_one(path, text, rule)

    def test_allow_and_unsafe_count_in_prod_and_in_the_tail(self):
        for name, rule, text in [("allow", "allow", "#[allow(x)]\nfn t() {}"), ("unsafe", "unsafe", "fn t() { unsafe { g() } }")]:
            with self.subTest(name):
                self.check_one(PROD, "fn f() {}\n#[cfg(test)]\nmod tests {\n" + text + "\n}\n", rule)


class Exceptions(unittest.TestCase):
    def line(self, rule="unwrap", reason="a reason", until="2026-12-31", code="fn f() { x.unwrap(); }"):
        return f"{code} // ratchet-allow({rule}): {reason} until {until}\n"

    def run_with(self, text, today=TODAY):
        return ratchet(self, {PROD: "fn f() {}\n"}, {PROD: text}, today=today)

    def test_valid_exception_is_not_counted(self):
        code, out = self.run_with(self.line())
        self.assertEqual(code, 0, out)

    def test_exception_holds_through_its_last_day(self):
        code, out = self.run_with(self.line(until="2026-12-02"))
        self.assertEqual(code, 0, out)

    def test_expired_exception_fails_with_file_and_line(self):
        code, out = self.run_with("fn g() {}\n" + self.line(until="2026-12-01"))
        self.assertEqual(code, 1, out)
        self.assertIn("src/a.rs:2:", out)
        self.assertIn("expired on 2026-12-01", out)

    def test_exception_expires_with_the_clock(self):
        text = self.line(until="2026-12-31")
        self.assertEqual(self.run_with(text, today="2026-12-31")[0], 0)
        self.assertEqual(self.run_with(text, today="2027-01-01")[0], 1)

    def test_exception_excuses_its_own_rule_only(self):
        text = self.line(rule="allow", code="#[allow(x)] fn f() { y.unwrap(); }")
        code, out = self.run_with(text)
        self.assertEqual(code, 1, out)
        self.assertIn("unwrap: src/a.rs +1", out)
        self.assertNotIn("allow: src/a.rs", out)

    def test_exception_excuses_its_own_line_only(self):
        code, out = self.run_with(self.line() + "fn g() { y.unwrap(); }\n")
        self.assertEqual(code, 1, out)
        self.assertIn("unwrap: src/a.rs +1", out)

    def test_malformed_exceptions_fail(self):
        cases = [
            ("no reason", "x.unwrap(); // ratchet-allow(unwrap): until 2026-12-31\n"),
            ("no date", "x.unwrap(); // ratchet-allow(unwrap): later\n"),
            ("bad date", self.line(until="2026-13-45")),
            ("unknown rule", self.line(rule="nope")),
            ("no colon", "x.unwrap(); // ratchet-allow(unwrap) a reason until 2026-12-31\n"),
        ]
        for name, text in cases:
            with self.subTest(name):
                code, out = self.run_with(text)
                self.assertEqual(code, 1, out)
                self.assertIn("src/a.rs:1: ", out)


class Update(unittest.TestCase):
    def tree(self, files):
        tree = Tree(self)
        tree.write(files)
        return tree

    def test_first_update_makes_the_baseline_with_every_rule(self):
        tree = self.tree({PROD: "fn f() { a.unwrap(); b.unwrap(); }\n", IN_TESTS_DIR: "fn t() { thread::sleep(d); }\n"})
        self.assertEqual(tree.run("update")[0], 0)
        self.assertEqual(tree.baseline(), {"unwrap": {PROD: 2}, "test-sleep": {IN_TESTS_DIR: 1}, "allow": {}, "unsafe": {}})

    def test_update_lowers_counts_and_drops_clean_files(self):
        tree = self.tree({"src/a.rs": "fn f() { a.unwrap(); b.unwrap(); }\n", "src/b.rs": "fn f() { a.unwrap(); }\n"})
        tree.run("update")
        tree.write({"src/a.rs": "fn f() { a.unwrap(); }\n", "src/b.rs": "fn f() {}\n"})
        self.assertEqual(tree.run("update")[0], 0)
        self.assertEqual(tree.baseline()["unwrap"], {"src/a.rs": 1})

    def test_update_refuses_growth_and_new_files(self):
        for name, after in [("grown", {PROD: "fn f() { a.unwrap(); b.unwrap(); }\n"}),
                            ("new", {PROD: "fn f() { a.unwrap(); }\n", "src/b.rs": "fn g() { a.unwrap(); }\n"})]:
            with self.subTest(name):
                tree = self.tree({PROD: "fn f() { a.unwrap(); }\n"})
                tree.run("update")
                tree.write(after)
                code, out = tree.run("update")
                self.assertEqual(code, 1, out)
                self.assertIn("refused", out)
                self.assertEqual(tree.baseline()["unwrap"], {PROD: 1})

    def test_rekey_accepts_a_move_and_nothing_else(self):
        old = {"src/a.rs": "fn f() { a.unwrap(); b.unwrap(); }\n", "src/b.rs": "fn f() { a.unwrap(); }\n"}
        cases = [
            ("a move", {"crates/x/a.rs": old["src/a.rs"], "crates/x/b.rs": old["src/b.rs"]}, 0),
            ("a move that shrinks", {"crates/x/a.rs": "fn f() { a.unwrap(); }\n", "src/b.rs": old["src/b.rs"]}, 0),
            ("a move that grows", {"crates/x/a.rs": "fn f() { 1.unwrap(); 2.unwrap(); 3.unwrap(); }\n", "src/b.rs": old["src/b.rs"]}, 1),
            ("a move plus a new file", {"crates/x/a.rs": old["src/a.rs"], "src/b.rs": old["src/b.rs"], "src/c.rs": "fn g() { a.unwrap(); }\n"}, 1),
            ("a move plus growth in place", {"crates/x/a.rs": old["src/a.rs"], "src/b.rs": "fn f() { a.unwrap(); b.unwrap(); }\n"}, 1),
        ]
        for name, after, want in cases:
            with self.subTest(name):
                tree = self.tree(old)
                tree.run("update")
                tree.write(after)
                self.assertEqual(tree.run("update")[0], 1, "without --rekey a move is refused")
                code, out = tree.run("update", "--rekey")
                self.assertEqual(code, want, out)

    def test_check_without_a_baseline_fails(self):
        tree = self.tree({PROD: "fn f() {}\n"})
        code, out = tree.run("check")
        self.assertEqual(code, 1, out)
        self.assertIn("no baseline", out)

    def test_target_and_hidden_directories_are_not_scanned(self):
        tree = self.tree({PROD: "fn f() {}\n"})
        for d in ("target/debug", ".claude/worktrees/x/src", "node_modules/p"):
            (tree.root / d).mkdir(parents=True)
            (tree.root / d / "gen.rs").write_text("fn f() { a.unwrap(); }\n", encoding="utf-8")
        tree.run("update")
        self.assertEqual(tree.baseline()["unwrap"], {})


if __name__ == "__main__":
    unittest.main()
