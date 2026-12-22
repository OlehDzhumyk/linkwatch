#!/usr/bin/env python3
"""Self-test for tools/check-scenarios.py. Run: python3 tools/test_check_scenarios.py.
Builds a fake tree (one doc, one test file) in a temporary folder."""
import contextlib
import importlib.util
import io
import tempfile
import unittest
from pathlib import Path

spec = importlib.util.spec_from_file_location("cs", Path(__file__).resolve().parent / "check-scenarios.py")
cs = importlib.util.module_from_spec(spec)
spec.loader.exec_module(cs)

DOC = """# Doc
## 6. Other
| A9 | not a scenario row of section 7 | x | y |
## 7. Scenarios
| # | Situation | Expected | Why |
|---|---|---|---|
| A1 | one | x | y |
| A2 | two | x | y |
## 8. Next
| A3 | after the section | x | y |
"""


class CheckScenarios(unittest.TestCase):
    def run_check(self, tests_rs, enforced=True):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            (root / "docs").mkdir()
            (root / "docs/X.md").write_text(DOC)
            (root / "src").mkdir()
            (root / "src/t.rs").write_text(tests_rs)
            cs.TABLES = [("docs/X.md", "## 7. Scenarios", "A", ["src/*.rs"], "a", enforced)]
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                rc = cs.check(root)
            return rc, out.getvalue()

    def test_rows_only_from_the_section(self):
        self.assertEqual([i for i, _ in cs.rows(DOC, "## 7. Scenarios", "A")], [("A", 1), ("A", 2)])

    def test_all_rows_have_tests(self):
        rc, out = self.run_check("fn a01_one() {}\nfn a02_two() {}\nfn a02_two_e2e() {}\n")
        self.assertEqual(rc, 0, out)
        self.assertIn("2 rows, 2 with a test", out)

    def test_row_without_test_fails(self):
        rc, out = self.run_check("fn a01_one() {}\n")
        self.assertEqual(rc, 1)
        self.assertIn("A2", out)

    def test_test_without_row_fails(self):
        rc, out = self.run_check("fn a01_one() {}\nfn a02_two() {}\nfn a05_gone() {}\n")
        self.assertEqual(rc, 1)
        self.assertIn("tests without a row: A5", out)

    def test_report_only_never_fails(self):
        rc, out = self.run_check("", enforced=False)
        self.assertEqual(rc, 0)
        self.assertIn("0 with a test (report only)", out)

    def run_skip_partial(self, doc, tests_rs):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            (root / "X.md").write_text(doc)
            (root / "t.rs").write_text(tests_rs)
            cs.TABLES = [("X.md", "", "A", ["*.rs"], "a", True, "partial")]
            with contextlib.redirect_stdout(io.StringIO()) as out:
                rc = cs.check(root)
            return rc, out.getvalue()

    def test_only_a_partial_row_needs_no_test(self):
        no_test = "rows without a test fn aNN_: A2"
        unknown = "rows with an unknown status (use tested, handled, partial, missing): A2"
        # (rest of row A2 after its id, has a test, text that the output must have; None = exit 0)
        table = [
            ("two | partial |", False, None),
            ("two | partial (no estimate) |", False, None),
            ("two | partial (part tested) |", True, None),
            ("two | tested (m) |", True, None),
            ("two | handled |", False, no_test),
            ("two | handled (no test) |", False, no_test),
            ("two | missing |", False, no_test),
            ("two | tested (m), partial (log) |", False, no_test),
            ("two | tested \\| partial |", False, no_test),
            ("a partial outage | handled |", False, no_test),
            ("partial | handled |", False, no_test),
            ("two | done |", True, unknown + " (done)"),
            ("two | partially |", True, unknown + " (partially)"),
            ("two | |", True, unknown + " (empty)"),
            ("partial ||", True, unknown + " (empty)"),
        ]
        for rest, has_test, expected in table:
            with self.subTest(row=rest, has_test=has_test):
                doc = f"| A1 | one | tested (m) |\n| A2 | {rest}\n"
                rc, out = self.run_skip_partial(doc, "fn a01_x() {}\n" + ("fn a02_y() {}\n" if has_test else ""))
                self.assertEqual(rc, 0 if expected is None else 1, out)
                self.assertIn(expected or "2 rows, ", out)

    def test_each_missing_row_is_named(self):
        doc = "| A1 | one | handled |\n| A2 | two | partial |\n| A3 | three | tested |\n"
        rc, out = self.run_skip_partial(doc, "")
        self.assertEqual(rc, 1)
        self.assertIn("3 rows, 0 with a test; 2 rows need one", out)
        self.assertIn("rows without a test fn aNN_: A1, A3\n", out)

    def test_letter_placeholder_in_prefix(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            (root / "t.rs").write_text("fn fs_b03_x() {}\nfn fs_a01_y() {}\n")
            self.assertEqual(cs.test_ids(root, ["*.rs"], "fs_{l}", "AB"), {("B", 3), ("A", 1)})

    def test_function_form_of_a_ui_test(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            (root / "t.mjs").write_text("export function fs_f05_x() {}\nexport async function fs_f06_y() {}\n")
            self.assertEqual(cs.test_ids(root, ["*.mjs"], "fs_{l}", "F"), {("F", 5), ("F", 6)})


if __name__ == "__main__":
    unittest.main(verbosity=0)
