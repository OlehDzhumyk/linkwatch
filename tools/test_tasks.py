#!/usr/bin/env python3
"""Self-test for tools/tasks.py. Run: python3 tools/test_tasks.py. Uses temporary directories."""
import contextlib
import io
import re
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import tasks  # noqa: E402

BODY = "\n## Why\nA reason.\n## Done when\n- [ ] A check.\n## How to check\nRun it.\n"


def write(root, num, slug="item", subdir="", body=BODY, **over):
    fields = {"id": num, "title": "T " + num, "status": "todo", "priority": "p2", "size": "s",
              "depends": "", "branch": ""}
    fields.update(over)
    folder = root / subdir
    folder.mkdir(parents=True, exist_ok=True)
    front = "".join(f"{k}: {v}\n" for k, v in fields.items())
    (folder / f"{num}-{slug}.md").write_text(f"---\n{front}---\n{body}", encoding="utf-8")


class TasksTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name) / "tasks"
        self.root.mkdir()
        (self.root / "README.md").write_text("# Tasks\n", encoding="utf-8")

    def tearDown(self):
        self.tmp.cleanup()

    def errors(self, patterns=()):
        return tasks.check(self.root, list(patterns))

    def assert_error(self, text, patterns=()):
        found = self.errors(patterns)
        self.assertTrue(any(text in e for e in found), f"{text!r} not in {found}")

    def test_valid_set_passes(self):
        write(self.root, "0001", depends="")
        write(self.root, "0002", depends="0001, 0003")
        write(self.root, "0003", subdir="done", status="done",
              body=BODY.replace("[ ]", "[x]"))
        self.assertEqual(self.errors(), [])

    def test_bad_values_and_names(self):
        write(self.root, "0001", status="open", priority="p9", size="xl")
        write(self.root, "0002", slug="Bad_Name")
        (self.root / "0003-wrong.md").write_text(
            (self.root / "0002-Bad_Name.md").read_text().replace("0002", "0009"), encoding="utf-8")
        for text in ("status 'open'", "priority 'p9'", "size 'xl'", "file name must be",
                     "differs from the file name"):
            self.assert_error(text)

    def test_missing_pieces(self):
        write(self.root, "0001", body="\n## Why\nx\n## Done when\nno boxes\n")
        (self.root / "0002-nofront.md").write_text("# Title\n", encoding="utf-8")
        for text in ("missing section '## How to check'", "no checkbox", "no front matter"):
            self.assert_error(text)

    def test_done_needs_checked_boxes(self):
        write(self.root, "0001", status="done")
        self.assert_error("a 'Done when' box is not checked")

    def test_graph_errors(self):
        write(self.root, "0001", depends="0002")
        write(self.root, "0002", depends="0001")
        write(self.root, "0003", depends="0099")
        write(self.root, "0004", depends="0004")
        write(self.root, "0004", slug="again")
        for text in ("depends cycle: 0001 -> 0002 -> 0001", "unknown id 0099", "on itself", "is also in"):
            self.assert_error(text)

    def test_next_picks_priority_and_ready(self):
        write(self.root, "0001", status="done", body=BODY.replace("[ ]", "[x]"))
        write(self.root, "0002", priority="p0", depends="0003")  # not ready: 0003 is todo
        write(self.root, "0003", priority="p3")
        write(self.root, "0004", priority="p1", depends="0001")
        write(self.root, "0005", priority="p1")
        write(self.root, "0006", priority="p0", status="blocked")
        loaded, errors = tasks.load(self.root)
        self.assertEqual(errors, [])
        self.assertEqual(tasks.next_task(loaded).id, "0004")  # p1, lowest id among ready p1
        self.assertIsNone(tasks.next_task([t for t in loaded if t.id == "0002"]))

    def test_privacy_pattern_fails_check(self):
        write(self.root, "0001", body=BODY + "My router is acme-9000.\n")
        self.assertEqual(self.errors(), [])
        patterns = [re.compile("acme-[0-9]+", re.I)]
        self.assert_error("matches a privacy pattern", patterns)
        self.assertNotIn("acme", " ".join(self.errors(patterns)))  # the text is not echoed

    def test_cli_exit_codes(self):
        def run(*args):
            with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
                return tasks.main(["--dir", str(self.root), *args])

        write(self.root, "0001")
        self.assertEqual(run("list", "--status", "todo"), 0)
        self.assertEqual(run("next"), 0)
        write(self.root, "0002", status="oops")
        self.assertEqual(run("check"), 1)


if __name__ == "__main__":
    unittest.main()
