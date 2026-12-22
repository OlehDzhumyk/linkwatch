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

HEAD = "| ID | Scenario | Status |\n|---|---|---|\n"
ROW_1 = "| A1 | one | tested |\n"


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
        found, errors, notes = cs.read_rows(DOC, "## 7. Scenarios", "A")
        self.assertEqual([(r.id, r.line) for r in found], [("A1", 7), ("A2", 8)])
        self.assertEqual((errors, notes), ([], []))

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

    def run_skip_partial(self, doc, tests_rs, named=None):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            (root / "X.md").write_text(doc)
            (root / "t.rs").write_text(tests_rs)
            cs.TABLES = [("X.md", "", "A", ["*.rs"], "a", True, "partial", named)[:8 if named else 7]]
            with contextlib.redirect_stdout(io.StringIO()) as out:
                rc = cs.check(root)
            return rc, out.getvalue()

    def test_only_a_partial_row_needs_no_test(self):
        no_test = "rows without a test fn aNN_: A2 (line 4)"
        unknown = "rows with an unknown status (use tested, handled, partial, missing): A2 (line 4: "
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
            ("two | done |", True, unknown + "done)"),
            ("two | partially |", True, unknown + "partially)"),
            ("two | |", True, unknown + "empty)"),
            ("partial ||", True, unknown + "empty)"),
            # The message has the text of the cell: a bold status is not "empty".
            ("two | **partial** |", True, unknown + "**partial**)"),
            ("two | Partial |", True, unknown + "Partial)"),
            ("two | partial-ish (x) |", True, unknown + "partial-ish (x))"),
        ]
        for rest, has_test, expected in table:
            with self.subTest(row=rest, has_test=has_test):
                doc = f"{HEAD}| A1 | one | tested (m) |\n| A2 | {rest}\n"
                rc, out = self.run_skip_partial(doc, "fn a01_x() {}\n" + ("fn a02_y() {}\n" if has_test else ""))
                self.assertEqual(rc, 0 if expected is None else 1, out)
                self.assertIn(expected or "2 rows, ", out)

    def test_each_missing_row_is_named(self):
        doc = HEAD + "| A1 | one | handled |\n| A2 | two | partial |\n| A3 | three | tested |\n"
        rc, out = self.run_skip_partial(doc, "")
        self.assertEqual(rc, 1)
        self.assertIn("3 rows, 0 with a test; 2 rows need one", out)
        self.assertIn("rows without a test fn aNN_: A1 (line 3), A3 (line 5)\n", out)

    def test_a_row_that_the_script_cannot_read_fails(self):
        # (text after the header and row A1 at line 3, tests besides a01_, message; the row starts at
        # line 4). A row with a readable id is `partial` or has its test, so only the reading fails.
        a02 = "fn a02_x() {}\n"
        table = [
            # Another number of cells than the header.
            ("| A2 | partial |", "", "line 4: the row has 2 cells, the header has 3: | A2 | partial |"),
            ("| A2 | tested", a02, "line 4: the row has 2 cells, the header has 3: | A2 | tested"),
            ("| A2 | a | b | partial |", "", "line 4: the row has 4 cells, the header has 3: "),
            ("| A2 | a \\| partial |", "", "line 4: the row has 2 cells, the header has 3: "),
            ("| A2 |", a02, "line 4: the row has 1 cells, the header has 3: | A2 |"),
            # An id that the script cannot read.
            ("| **A2** | two | partial |", "", "line 4: cannot read the id '**A2**' (use A and one or two digits): | **A2** |"),
            ("| G1 | two | handled |", "", "line 4: cannot read the id 'G1' "),
            ("| a2 | two | handled |", "", "line 4: cannot read the id 'a2' "),
            ("| A100 | two | handled |", "", "line 4: cannot read the id 'A100' "),
            ("| A2b | two | handled |", "", "line 4: cannot read the id 'A2b' "),
            ("| | two | handled |", "", "line 4: the id cell is empty "),
            ("  | G1 | two | handled |", "", "line 4: cannot read the id 'G1' "),
            ("**A2** | two | handled", "", "line 4: cannot read the id '**A2**' "),
            ("|---|---|---|", "", "line 4: cannot read the id '---' "),
            # A section with a new letter, and tables with another first or last header cell.
            ("\n## G. New\n\n" + HEAD + "| G1 | x | handled |", "", "line 9: cannot read the id 'G1' "),
            ("\n| Code | What | Status |\n|:--|---|--:|\n| G1 | x | handled |", "", "line 7: cannot read the id 'G1' "),
            ("\n| **ID** | What | State |\n|---|---|---|\n| G1 | x | handled |", "", "line 7: cannot read the id 'G1' "),
            # A row that a blank line, a bad separator or a quote cut off from its header.
            ("\n| G1 | x | handled |", "", "line 5: a scenario row outside a table (no header above it): | G1 |"),
            ("\n| **A2** | x | handled |", "", "line 5: a scenario row outside a table "),
            ("\n| ID | What | Status |\n|---|---|\n| G1 | x | handled |", "", "line 7: a scenario row outside a table "),
            ("\n> | G1 | x | handled |", "", "line 5: a scenario row outside a table "),
            # The same id twice, in one section and in two.
            ("| A1 | two | partial |", "", "line 4: the id A1 is also at line 3: | A1 | two | partial |"),
            ("| A01 | two | partial |", "", "line 4: the id A1 is also at line 3: "),
            ("\n## B. Next\n\n" + HEAD + "| A1 | x | partial |", "", "line 9: the id A1 is also at line 3: "),
            # An open code block hides the rest of the document.
            ("\n```\n| G1 | x | handled |", "", "line 5: a code block starts here and does not end"),
        ]
        for rest, tests_rs, expected in table:
            with self.subTest(rest=rest):
                rc, out = self.run_skip_partial(f"{HEAD}{ROW_1}{rest}\n", "fn a01_x() {}\n" + tests_rs)
                self.assertEqual(rc, 1, out)
                self.assertIn(expected, out)

    def test_text_that_is_no_scenario_row_gives_no_error(self):
        table = [
            "| A2 | two \\| three | partial |",  # an escaped | is text
            "| A2 | two | partial",  # the last | is optional
            "| A2 | two | partial (`a \\| b`) |",
            "A2 | two | partial",
            "\n```text\n" + HEAD + "| G1 | x | handled |\n```",
            "\n~~~\n```\n| **A1** | x |\n~~~",
            "\n    | ID | x |\n    |---|---|\n    | G1 | x |",
            "\n| Situation | Test |\n|---|---|\n| a gap | `x` |",
            "\n| only a line of text\n| x | y |",
            "<!-- a comment ends the table -->",
            "- a list item ends the table",
        ]
        for rest in table:
            with self.subTest(rest=rest):
                rc, out = self.run_skip_partial(f"{HEAD}{ROW_1}{rest}\n", "fn a01_x() {}\n")
                self.assertEqual(rc, 0, out)
                self.assertEqual(len(out.splitlines()), 1, out)
                self.assertIn(f"{2 if 'A2' in rest else 1} rows, 1 with a test", out)

    def test_ids_in_another_table_give_a_note_and_no_error(self):
        doc = HEAD + ROW_1 + "\n| Scenario | Task |\n|---|---|\n| A1 | 0152 |\n"
        rc, out = self.run_skip_partial(doc, "fn a01_x() {}\n")
        self.assertEqual(rc, 0, out)
        self.assertIn("line 7: not read, the table at line 5 is no scenario table: | A1 | 0152 |", out)

    def test_a_named_test_covers_its_row(self):
        named = {"A1b": ("t.rs", "a_name")}
        both = HEAD + ROW_1 + "| A1b | two | tested |\n"
        table = [
            (both, "fn a01_x() {}\nfn a_name() {}\n", None),
            (both, "fn a01_x() {}\nfn a_name_2() {}\n", "rows without a test fn aNN_: A1b (line 4, fn a_name)"),
            (HEAD + ROW_1, "fn a01_x() {}\nfn a_name() {}\n", "tests without a row: A1b"),
        ]
        for doc, tests_rs, expected in table:
            with self.subTest(expected=expected):
                rc, out = self.run_skip_partial(doc, tests_rs, named=named)
                self.assertEqual(rc, 0 if expected is None else 1, out)
                self.assertIn(expected or "2 rows, 2 with a test", out)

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
