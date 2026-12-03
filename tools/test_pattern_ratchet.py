#!/usr/bin/env python3
"""Self-test for tools/pattern-ratchet.py and the shared tools/ratchetlib.py. Run: python3 tools/test_pattern_ratchet.py.
It builds temporary source trees (`--root`); it never reads the repository it runs in."""
import datetime
import fnmatch
import importlib.util
import io
import json
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path

import ratchetlib

SPEC = importlib.util.spec_from_file_location("pattern_ratchet", Path(__file__).resolve().parent / "pattern-ratchet.py")
RATCHET = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(RATCHET)
TODAY = "2026-12-02"
TODAY_DATE = datetime.date(2026, 12, 2)
PROD = "src/a.rs"
IN_TESTS_DIR = "src/web/tests/a.rs"
ALLOW = "#[allow(x)]\nfn f() {}\n"


def allows(n: int) -> str:
    return "#[allow(x)]\n" * n + "fn f() {}\n"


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
        ("sleep up (std)", "test-sleep", IN_TESTS_DIR, "fn t() {}\n", "fn t() { std::thread::sleep(d); }\n", True),
        ("sleep up (tokio)", "test-sleep", IN_TESTS_DIR, "fn t() {}\n", "async fn t() { tokio::time::sleep(d).await; }\n", True),
        ("sleep up (use thread)", "test-sleep", IN_TESTS_DIR, "fn t() {}\n", "fn t() { thread::sleep(d); }\n", True),
        ("sleep down", "test-sleep", IN_TESTS_DIR, "fn t() { thread::sleep(d); thread::sleep(d); }\n", "fn t() { thread::sleep(d); }\n", False),
        ("sleep in prod is allowed", "test-sleep", PROD, "fn f() {}\n", "fn f() { std::thread::sleep(d); }\n", False),
        ("wall clock up (Instant)", "test-wall-clock", IN_TESTS_DIR, "fn t() {}\n", "fn t() { let t = std::time::Instant::now(); }\n", True),
        ("wall clock up (use Instant)", "test-wall-clock", IN_TESTS_DIR, "fn t() {}\n", "fn t() { let t = Instant::now(); }\n", True),
        ("wall clock up (tokio Instant)", "test-wall-clock", IN_TESTS_DIR, "fn t() {}\n", "fn t() { let d = tokio::time::Instant::now(); }\n", True),
        ("wall clock up (SystemTime)", "test-wall-clock", IN_TESTS_DIR, "fn t() {}\n", "fn t() { let t = SystemTime::now(); }\n", True),
        ("wall clock up (elapsed)", "test-wall-clock", IN_TESTS_DIR, "fn t() {}\n", "fn t() { assert!(t.elapsed() < d); }\n", True),
        ("wall clock up in a test file with a baseline hit", "test-wall-clock", "src/run/tests.rs",
         "fn t() { let t = Instant::now(); }\n", "fn t() { let t = Instant::now(); let u = Instant::now(); }\n", True),
        ("wall clock up in the #[cfg(test)] tail", "test-wall-clock", PROD,
         "fn f() {}\n#[cfg(test)]\nmod tests {}\n", "fn f() {}\n#[cfg(test)]\nmod tests { fn t() { Instant::now(); } }\n", True),
        ("wall clock down", "test-wall-clock", IN_TESTS_DIR, "fn t() { Instant::now(); t.elapsed(); }\n", "fn t() { Instant::now(); }\n", False),
        ("wall clock in prod is allowed", "test-wall-clock", PROD, "fn f() {}\n", "fn f() { let t = Instant::now(); t.elapsed(); }\n", False),
        ("a name that only ends in elapsed", "test-wall-clock", IN_TESTS_DIR, "fn t() {}\n", "fn t() { x.time_elapsed(); y.elapsed_ms(); }\n", False),
        ("allow up", "allow", PROD, "fn f() {}\n", "#[allow(dead_code)]\nfn f() {}\n", True),
        ("inner allow up", "allow", PROD, "fn f() {}\n", "#![allow(dead_code)]\nfn f() {}\n", True),
        ("allow up in a test file", "allow", IN_TESTS_DIR, "fn t() {}\n", "#[allow(dead_code)]\nfn t() {}\n", True),
        ("allow down", "allow", PROD, "#[allow(a)]\n#[allow(b)]\nfn f() {}\n", "#[allow(a)]\nfn f() {}\n", False),
        ("expect is the fix", "allow", PROD, "fn f() {}\n", '#[expect(dead_code, reason = "x")]\nfn f() {}\n', False),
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
        needles = {"test-sleep": "tokio::time::pause", "test-wall-clock": "1000 times", "allow": "#[expect("}
        for name, rule, path, before, after, must_fail in self.CASES:
            if must_fail and rule in needles:
                with self.subTest(name):
                    _, out = ratchet(self, {path: before}, {path: after})
                    self.assertIn(needles.pop(rule), out)

    def test_new_file_fails(self):
        new_test = "src/web/tests/new.rs"
        for rule, path, text in [("allow", "src/new.rs", "#[allow(x)]\nfn f() {}\n"),
                                 ("test-sleep", new_test, "fn t() { thread::sleep(d); }\n"),
                                 ("test-wall-clock", new_test, "fn t() { Instant::now(); }\n")]:
            with self.subTest(rule):
                code, out = ratchet(self, {PROD: "fn f() {}\n"}, {PROD: "fn f() {}\n", path: text})
                self.assertEqual(code, 1, out)
                self.assertIn(f"{rule}: {path} +1 (now 1, not in the baseline", out)

    def test_new_file_without_a_hit_passes(self):
        code, out = ratchet(self, {PROD: "fn f() {}\n"}, {PROD: "fn f() {}\n", "src/new.rs": "fn g() {}\n"})
        self.assertEqual(code, 0, out)

    def test_other_file_may_not_use_the_room_of_a_shrunk_one(self):
        code, out = ratchet(self, {"src/a.rs": ALLOW, "src/b.rs": "fn g() {}\n"},
                            {"src/a.rs": "fn f() {}\n", "src/b.rs": ALLOW})
        self.assertEqual(code, 1, out)
        self.assertIn("allow: src/b.rs +1", out)

    def test_shrink_is_reported_not_failed(self):
        code, out = ratchet(self, {PROD: ALLOW}, {PROD: "fn f() {}\n"})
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

    def test_sleep_scope(self):
        sleep = "fn t() { std::thread::sleep(d); }\n"
        cases = [
            ("in the #[cfg(test)] tail", PROD, "fn f() {}\n#[cfg(test)]\nmod tests {\n    " + sleep + "}\n", "test-sleep"),
            ("in tests/ dir", IN_TESTS_DIR, sleep, "test-sleep"),
            ("in tests.rs", "src/run/tests.rs", sleep, "test-sleep"),
            ("in *_tests.rs", "src/run/a_tests.rs", sleep, "test-sleep"),
            ("in prod before the test module", PROD, sleep + "#[cfg(test)]\nmod tests {}\n", None),
            ("in prod, out-of-line test module before it", PROD, "#[cfg(test)]\nmod tests;\n" + sleep, None),
            ("in prod, out-of-line test module with attributes", PROD, "#[cfg(test)]\n#[path = \"x.rs\"]\nmod tests;\n" + sleep, None),
            ("in a tail with other attributes", PROD, "fn f() {}\n#[cfg(test)]\n#[a_b]\nmod tests { " + sleep + "}\n", "test-sleep"),
            ("in a top-level tests/ dir", "tests/it.rs", sleep, "test-sleep"),
            ("in test_util.rs", "src/web/test_util.rs", sleep, "test-sleep"),
            ("a name that only ends in tests", "src/contests.rs", sleep, None),
            ("a dir that only ends in tests", "src/contests/a.rs", sleep, None),
            ("an indented #[cfg(test)] is no tail", PROD, "impl A {\n    #[cfg(test)]\n    fn new() {}\n}\n" + sleep, None),
        ]
        for name, path, text, rule in cases:
            with self.subTest(name):
                self.check_one(path, text, rule)

    def test_inline_cfg_test_item_ends_at_its_closing_brace(self):
        """Task 0168 item 1: prod code after an inline `#[cfg(test)]` item is prod."""
        sleep = "fn t() { std::thread::sleep(d); }\n"
        inline_sleep = "#[cfg(test)]\nfn serve() {\n    thread::sleep(d);\n}\n"
        cases = [
            ("prod after an inline test fn", "#[cfg(test)]\nfn serve() {\n}\n" + sleep, None),
            ("a sleep inside an inline test fn", inline_sleep, "test-sleep"),
            ("a signature over lines, `;` in an array type, `}` in a string",
             "#[cfg(test)]\npub async fn serve(\n    a: [u8; 4],\n) -> R {\n    let s = \"}\";\n}\n" + sleep, None),
            ("prod between two inline test items", "#[cfg(test)]\nfn a() {}\n" + sleep + inline_sleep, "test-sleep"),
            ("prod after an inline test const", "#[cfg(test)]\nconst A: T = T { a: 1 };\n" + sleep, None),
            ("prod after an inline test module", "#[cfg(test)]\nmod tests {\n    fn t() {}\n}\n" + sleep, None),
            ("a cfg(test) line inside a raw string", 'const S: &str = r#"\n#[cfg(test)]\nfn t() {\n"#;\n' + sleep, None),
        ]
        for name, text, rule in cases:
            with self.subTest(name):
                self.check_one(PROD, text, rule)

    def test_sleep_import_is_seen(self):
        """Task 0168 item 3: `use tokio::time::{sleep, timeout};` then `sleep(d)`."""
        call = "async fn t() { sleep(d).await; }\n"
        cases = [
            ("braces", "use tokio::time::{sleep, timeout};\n" + call, "test-sleep"),
            ("single use", "use tokio::time::sleep;\n" + call, "test-sleep"),
            ("std thread", "use std::thread::sleep;\nfn t() { sleep(d); }\n", "test-sleep"),
            ("self and sleep", "use std::thread::{self, sleep};\nfn t() { sleep(d); }\n", "test-sleep"),
            ("nested braces", "use tokio::{sync::mpsc, time::{sleep, Duration}};\n" + call, "test-sleep"),
            ("alias", "use tokio::time::sleep as nap;\nasync fn t() { nap(d).await; }\n", "test-sleep"),
            ("an import with no call", "use tokio::time::sleep;\nfn t() {}\n", None),
            ("an own function of that name", "fn sleep(d: D) {}\nfn t() { sleep(d); }\n", None),
            ("a method of that name", "use tokio::time::timeout;\nfn t() { x.sleep(d); }\n", None),
            ("another crate's sleep", "use other::sleep;\nfn t() { sleep(d); }\n", None),
        ]
        for name, text, rule in cases:
            with self.subTest(name):
                self.check_one(IN_TESTS_DIR, text, rule)

    def test_strings_and_comments_are_blanked_over_lines(self):
        """Task 0168 item 4: a raw string, a multi-line string or a block comment hides no code and shows none."""
        sleep = "thread::sleep(d);"
        cases = [
            ("code after a raw string with a quote", f'fn t() {{ let s = r#"a"b"#; {sleep} let t = "z"; }}\n', "test-sleep"),
            ("a raw string with a hash", f'fn t() {{ let s = r##"a"#b"##; {sleep} }}\n', "test-sleep"),
            ("a char quote", f"fn t() {{ let c = '\"'; {sleep} }}\n", "test-sleep"),
            ("a lifetime", f"fn t<'a>(x: &'a str) {{ {sleep} }}\n", "test-sleep"),
            ("a pattern in a raw string", f'fn t() {{ let s = r#"{sleep}"#; }}\n', None),
            ("a pattern in a multi-line string", f'fn t() {{ let s = "a\n{sleep}\nb"; }}\n', None),
            ("a pattern in a multi-line raw string", 'fn t() { let s = r#"\n#[allow(x)]\n"#; }\n', None),
            ("a pattern in a block comment", f"/* a\n{sleep}\n*/ fn t() {{}}\n", None),
            ("a pattern in a nested block comment", f"/* a /* b */\n{sleep} */ fn t() {{}}\n", None),
            ("code after a block comment", f"/* a\n*/ fn t() {{ {sleep} }}\n", "test-sleep"),
        ]
        for name, text, rule in cases:
            with self.subTest(name):
                self.check_one(IN_TESTS_DIR, text, rule)

    def test_file_included_by_a_cfg_test_mod_is_test_code(self):
        """Task 0168 item 2: `#[cfg(test)] mod demo;` in the parent makes `demo.rs` test code."""
        sleep = "fn t() { std::thread::sleep(d); }\n"
        declare = "#[cfg(test)]\nmod demo;\n"
        cases = [
            ("parent mod.rs", {"src/web/mod.rs": declare}, "src/web/demo.rs", "test-sleep"),
            ("parent with pub(crate)", {"src/web/mod.rs": "#[cfg(test)]\npub(crate) mod demo;\n"}, "src/web/demo.rs", "test-sleep"),
            ("parent with attributes between", {"src/web/mod.rs": "#[cfg(test)]\n#[a_b]\nmod demo;\n"}, "src/web/demo.rs", "test-sleep"),
            ("parent web.rs", {"src/web.rs": declare}, "src/web/demo.rs", "test-sleep"),
            ("parent lib.rs", {"crates/x/src/lib.rs": declare}, "crates/x/src/demo.rs", "test-sleep"),
            ("child dir mod.rs", {"src/web/mod.rs": declare}, "src/web/demo/mod.rs", "test-sleep"),
            ("path attribute", {"src/a.rs": '#[cfg(test)]\n#[path = "a_cases.rs"]\nmod cases;\n'}, "src/a_cases.rs", "test-sleep"),
            ("a child of a test file", {"src/web/mod.rs": declare, "src/web/demo.rs": "mod sub;\n"}, "src/web/demo/sub.rs", "test-sleep"),
            ("declared without cfg(test)", {"src/web/mod.rs": "mod demo;\n"}, "src/web/demo.rs", None),
            ("another module is the test one", {"src/web/mod.rs": "#[cfg(test)]\nmod other;\nmod demo;\n"}, "src/web/demo.rs", None),
            ("a file in another directory", {"src/web/mod.rs": declare}, "src/other/demo.rs", None),
        ]
        for name, base, path, rule in cases:
            with self.subTest(name):
                files = {**base, path: "fn f() {}\n"}
                code, out = ratchet(self, files, {**files, path: sleep})
                self.assertEqual(code, 0 if rule is None else 1, out)
                if rule:
                    self.assertIn(f"FAIL {rule}: {path} +1", out)

    def test_allow_counts_in_prod_and_in_the_tail(self):
        self.check_one(PROD, "fn f() {}\n#[cfg(test)]\nmod tests {\n#[allow(x)]\nfn t() {}\n}\n", "allow")


class Exceptions(unittest.TestCase):
    def line(self, rule="allow", reason="a reason", until="2026-12-31", code="#[allow(x)] fn f() {}"):
        return f"{code} // ratchet-allow({rule}): {reason} until {until}\n"

    def run_with(self, text, today=TODAY, path=PROD):
        return ratchet(self, {path: "fn f() {}\n"}, {path: text}, today=today)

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
        text = self.line(rule="allow", code="#[allow(x)] fn f() { thread::sleep(d); }")
        code, out = self.run_with(text, path=IN_TESTS_DIR)
        self.assertEqual(code, 1, out)
        self.assertIn(f"test-sleep: {IN_TESTS_DIR} +1", out)
        self.assertNotIn(f"allow: {IN_TESTS_DIR}", out)

    def test_exception_excuses_its_own_line_only(self):
        code, out = self.run_with(self.line() + "#[allow(y)] fn g() {}\n")
        self.assertEqual(code, 1, out)
        self.assertIn("allow: src/a.rs +1", out)

    def test_malformed_exceptions_fail(self):
        cases = [
            ("no reason", "#[allow(x)] // ratchet-allow(allow): until 2026-12-31\n"),
            ("no date", "#[allow(x)] // ratchet-allow(allow): later\n"),
            ("bad date", self.line(until="2026-13-45")),
            ("unknown rule", self.line(rule="nope")),
            ("no colon", "#[allow(x)] // ratchet-allow(allow) a reason until 2026-12-31\n"),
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
        tree = self.tree({PROD: allows(2), IN_TESTS_DIR: "fn t() { thread::sleep(d); }\n"})
        self.assertEqual(tree.run("update")[0], 0)
        self.assertEqual(tree.baseline(), {"test-sleep": {IN_TESTS_DIR: 1}, "test-wall-clock": {}, "allow": {PROD: 2}})

    def test_update_lowers_counts_and_drops_clean_files(self):
        tree = self.tree({"src/a.rs": allows(2), "src/b.rs": allows(1)})
        tree.run("update")
        tree.write({"src/a.rs": allows(1), "src/b.rs": "fn f() {}\n"})
        self.assertEqual(tree.run("update")[0], 0)
        self.assertEqual(tree.baseline()["allow"], {"src/a.rs": 1})

    def test_update_refuses_growth_and_new_files(self):
        for name, after in [("grown", {PROD: allows(2)}),
                            ("new", {PROD: allows(1), "src/b.rs": allows(1)})]:
            with self.subTest(name):
                tree = self.tree({PROD: allows(1)})
                tree.run("update")
                tree.write(after)
                code, out = tree.run("update")
                self.assertEqual(code, 1, out)
                self.assertIn("refused", out)
                self.assertEqual(tree.baseline()["allow"], {PROD: 1})

    def test_rekey_accepts_a_move_and_nothing_else(self):
        old = {"src/a.rs": allows(2), "src/b.rs": allows(1)}
        cases = [
            ("a move", {"crates/x/a.rs": old["src/a.rs"], "crates/x/b.rs": old["src/b.rs"]}, 0),
            ("a move that shrinks", {"crates/x/a.rs": allows(1), "src/b.rs": old["src/b.rs"]}, 0),
            ("a move that grows", {"crates/x/a.rs": allows(3), "src/b.rs": old["src/b.rs"]}, 1),
            ("a move plus a new file", {"crates/x/a.rs": old["src/a.rs"], "src/b.rs": old["src/b.rs"], "src/c.rs": allows(1)}, 1),
            ("a move plus growth in place", {"crates/x/a.rs": old["src/a.rs"], "src/b.rs": allows(2)}, 1),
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
            (tree.root / d / "gen.rs").write_text(allows(1), encoding="utf-8")
        tree.run("update")
        self.assertEqual(tree.baseline()["allow"], {})


class IsTestFile(unittest.TestCase):
    # (path, is a test file). The same table the three old copies disagreed on.
    CASES = [
        ("src/run/tests.rs", True),
        ("src/test_util.rs", True),
        ("src/session/analysis_tests/perf_tests.rs", True),
        ("src/web/api/tests/report.rs", True),
        ("crates/lw-core/src/tests/mod.rs", True),
        ("src/tests/a.rs", True),
        ("src/run/mod.rs", False),
        ("src/speed.rs", False),
        ("src/attests.rs", False),
        ("src/tests_helper.rs", False),
        ("src/tests", False),  # a file named `tests`, not a directory
    ]

    def test_table(self):
        for path, expected in self.CASES:
            with self.subTest(path):
                self.assertEqual(ratchetlib.is_test_file(path), expected)

    def test_globs_agree_with_the_function(self):
        for path, _ in self.CASES:
            with self.subTest(path):
                by_glob = any(fnmatch.fnmatchcase(path, g) for g in ratchetlib.TEST_GLOBS)
                self.assertEqual(by_glob, ratchetlib.is_test_file(path))


class UntilProblem(unittest.TestCase):
    def test_cases(self):
        for text, expected in [("2026-12-02", None), ("2026-12-31", None),
                               ("2026-12-01", "exception expired on 2026-12-01: fix it"),
                               ("2026-13-45", "malformed exception: 2026-13-45 is not a date")]:
            with self.subTest(text):
                self.assertEqual(ratchetlib.until_problem(text, TODAY_DATE, "fix it"), expected)


if __name__ == "__main__":
    unittest.main()
