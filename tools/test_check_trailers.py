#!/usr/bin/env python3
"""Self-test for tools/check-trailers.py. Run: python3 tools/test_check_trailers.py.
Builds temporary git repositories; it never touches the repository it runs in."""
import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent / "check-trailers.py"
GOLDEN = "testdata/golden/net-a/expect.json"
SNAPSHOT = "testdata/golden/net-a/snapshot.json"
ORACLE = "src/analyze/golden_tests.rs"
BASELINE = "tools/size-baseline.json"
PATTERN = "tools/pattern-baseline.json"
DOC_PATHS = "tools/doc-paths-baseline.json"
DOC_PATHS_JSON = {"src/old.rs": {"docs/A.md": 2, "docs/B.md": 1}, "src/gone.rs": {"docs/A.md": 1}}
PATTERN_JSON = {"unwrap": {"src/a.rs": 3, "src/b.rs": 1}, "test-sleep": {}, "allow": {"src/a.rs": 1}, "unsafe": {}}
BASE_JSON = {"fn_max": 80, "functions": {"src/a.rs::f": 100, "src/a.rs::g": 90}, "files": {"src/a.rs": 600}}
ENV = {**os.environ, "GIT_AUTHOR_NAME": "t", "GIT_AUTHOR_EMAIL": "t@example.invalid",
       "GIT_COMMITTER_NAME": "t", "GIT_COMMITTER_EMAIL": "t@example.invalid",
       "GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_SYSTEM": os.devnull}


class Repo:
    def __init__(self, root):
        self.root = Path(root)
        self.git("init", "-q", "-b", "master")

    def git(self, *args):
        p = subprocess.run(["git", *args], cwd=self.root, env=ENV, capture_output=True, text=True)
        if p.returncode != 0:
            raise AssertionError(f"git {args}: {p.stderr}")
        return p.stdout.strip()

    def write(self, path, text):
        f = self.root / path
        f.parent.mkdir(parents=True, exist_ok=True)
        f.write_text(text, encoding="utf-8")

    def commit(self, msg):
        self.git("add", "-A")
        self.git("commit", "-q", "--allow-empty", "-m", msg)

    def check(self, rng):
        p = subprocess.run([sys.executable, str(SCRIPT), rng], cwd=self.root, env=ENV, capture_output=True, text=True)
        return p.returncode, p.stdout + p.stderr


def baseline():
    return json.loads(json.dumps(BASE_JSON))


class TrailersTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.repo = Repo(self.tmp.name)
        self.repo.write(GOLDEN, "{}")
        self.repo.write(SNAPSHOT, "{}")
        self.repo.write(BASELINE, json.dumps(BASE_JSON))
        self.repo.write(PATTERN, json.dumps(PATTERN_JSON))
        self.repo.write(DOC_PATHS, json.dumps(DOC_PATHS_JSON))
        self.repo.commit("start")
        self.base = self.repo.git("rev-parse", "HEAD")

    def tearDown(self):
        self.tmp.cleanup()

    def put(self, msg, path, content):
        self.repo.write(path, content if isinstance(content, str) else json.dumps(content))
        self.repo.commit(msg)

    def run_check(self):
        return self.repo.check(f"{self.base}..HEAD")

    def assertFails(self, needle):
        code, out = self.run_check()
        self.assertEqual(code, 1, out)
        self.assertIn(needle, out)

    def assertPasses(self):
        code, out = self.run_check()
        self.assertEqual(code, 0, out)

    def test_empty_range_passes(self):
        self.assertPasses()

    def test_unrelated_change_needs_no_trailer(self):
        self.put("code", "src/a.rs", "fn a() {}")
        self.put("docs", "testdata/golden/README.md", "how to add a fixture")
        self.put("fixture notes", "testdata/golden/net-a/README.md", "where it came from")
        self.assertPasses()

    def test_fixture_input_change_needs_the_trailer(self):
        # the expectations stay, the recorded input under them changes: still a golden change
        self.put("trim the input", "testdata/golden/net-a/samples-20260115.jsonl", "{}\n")
        self.assertFails("samples-20260115.jsonl")

    def test_comparator_change_needs_the_trailer(self):
        self.put("start", ORACLE, "fn round(x: f64) -> f64 { (x * 1e4).round() }")
        self.base = self.repo.git("rev-parse", "HEAD")
        self.put("looser", ORACLE, "fn round(x: f64) -> f64 { (x * 1e1).round() }")
        self.assertFails("golden_tests.rs")

    def test_comparator_pure_move_needs_nothing(self):
        self.put("start", ORACLE, "fn round() {}")
        self.base = self.repo.git("rev-parse", "HEAD")
        self.repo.git("rm", "-q", ORACLE)
        self.repo.write("crates/lw-core/src/analyze/golden_tests.rs", "fn round() {}")
        self.repo.commit("move into lw-core")
        self.assertPasses()

    def test_golden_change_without_trailer_fails(self):
        self.put("tweak", GOLDEN, '{"a": 1}')
        self.assertFails("Golden-change")

    def test_snapshot_change_without_trailer_fails(self):
        self.put("tweak", SNAPSHOT, '{"a": 1}')
        self.assertFails("snapshot.json")

    def test_new_and_deleted_golden_files_need_the_trailer(self):
        self.put("new fixture", "testdata/golden/net-b/expect_extra.json", "{}")
        self.assertFails("net-b/expect_extra.json")

    def test_golden_change_with_trailer_passes(self):
        self.put("tweak\n\nWhy the text changed.\n\nGolden-change: new field in the report", GOLDEN, '{"a": 1}')
        self.assertPasses()

    def test_empty_reason_fails(self):
        self.put("tweak\n\nGolden-change:", GOLDEN, '{"a": 1}')
        self.assertFails("Golden-change")

    def test_other_trailer_does_not_count(self):
        self.put("tweak\n\nBaseline-change: no", GOLDEN, '{"a": 1}')
        self.assertFails("Golden-change")

    def test_trailer_is_found_in_any_letter_case(self):
        self.put("tweak\n\ngolden-change: reason", GOLDEN, '{"a": 1}')
        self.assertPasses()

    def test_every_commit_of_the_range_is_checked(self):
        self.put("ok\n\nGolden-change: a", GOLDEN, '{"a": 1}')
        self.put("bad", SNAPSHOT, '{"b": 2}')
        self.assertFails("snapshot.json")

    def test_baseline_cases(self):
        cases = [
            ("a number grows", {"functions": {"src/a.rs::f": 101, "src/a.rs::g": 90}}, True),
            ("an entry is added", {"functions": {"src/a.rs::f": 100, "src/a.rs::g": 90, "src/b.rs::h": 81}}, True),
            ("a file entry is added", {"files": {"src/a.rs": 600, "src/b.rs": 501}}, True),
            ("a limit goes up", {"fn_max": 100}, True),
            ("a number shrinks", {"functions": {"src/a.rs::f": 99, "src/a.rs::g": 90}}, False),
            ("an entry is removed", {"functions": {"src/a.rs::f": 100}}, False),
            ("a limit goes down", {"fn_max": 70}, False),
            ("nothing changes in the numbers", {}, False),
            # a re-key after a move: the same values under new keys
            ("a re-key", {"functions": {"src/b.rs::f": 100, "src/b.rs::g": 90}, "files": {"src/b.rs": 600}}, False),
            ("a re-key that also shrinks", {"functions": {"src/b.rs::f": 95, "src/a.rs::g": 90}}, False),
            ("a re-key that grows", {"functions": {"src/b.rs::f": 101, "src/a.rs::g": 90}}, True),
            ("a re-key plus a new entry", {"functions": {"src/b.rs::f": 100, "src/b.rs::g": 90, "src/b.rs::h": 81}}, True),
            ("a re-key across sections", {"functions": {"src/a.rs::g": 90}, "files": {"src/a.rs": 600, "src/b.rs": 100}}, True),
        ]
        for name, change, must_fail in cases:
            with self.subTest(name):
                data = baseline()
                data.update(change)
                self.repo.git("checkout", "-q", "-B", "case", self.base)
                self.put(name, BASELINE, json.dumps(data, indent=4))
                code, out = self.run_check()
                self.assertEqual(code, 1 if must_fail else 0, out)
                if must_fail:
                    self.assertIn("Baseline-change", out)

    def test_pattern_baseline_cases(self):
        def with_(**change):
            data = json.loads(json.dumps(PATTERN_JSON))
            data.update(change)
            return data

        cases = [
            ("a count grows", with_(unwrap={"src/a.rs": 4, "src/b.rs": 1}), True),
            ("a file is added to a rule", with_(unwrap={"src/a.rs": 3, "src/b.rs": 1, "src/c.rs": 1}), True),
            ("a rule gets its first file", with_(**{"test-sleep": {"src/a.rs": 1}}), True),
            ("a new rule appears", {**with_(), "todo": {"src/a.rs": 1}}, True),
            ("a count shrinks", with_(unwrap={"src/a.rs": 2, "src/b.rs": 1}), False),
            ("a file is removed", with_(unwrap={"src/a.rs": 3}), False),
            ("a rule is emptied", with_(allow={}), False),
            ("nothing changes", with_(), False),
            ("a re-key after a move", with_(unwrap={"crates/x/a.rs": 3, "crates/x/b.rs": 1}), False),
            ("a re-key that shrinks", with_(unwrap={"crates/x/a.rs": 2, "src/b.rs": 1}), False),
            ("a re-key that grows", with_(unwrap={"crates/x/a.rs": 4, "src/b.rs": 1}), True),
            ("a re-key into another rule", {**with_(unwrap={"src/b.rs": 1}), "allow": {"src/a.rs": 1, "crates/x/a.rs": 3}}, True),
        ]
        for name, data, must_fail in cases:
            with self.subTest(name):
                self.repo.git("checkout", "-q", "-B", "case", self.base)
                self.put(name, PATTERN, json.dumps(data, indent=2))
                code, out = self.run_check()
                self.assertEqual(code, 1 if must_fail else 0, out)
                if must_fail:
                    self.assertIn("Baseline-change", out)
                    self.assertIn(PATTERN, out)

    def test_doc_paths_baseline_cases(self):
        cases = [
            ("a count grows", {**DOC_PATHS_JSON, "src/old.rs": {"docs/A.md": 3, "docs/B.md": 1}}, True),
            ("a miss is added in a doc", {**DOC_PATHS_JSON, "src/old.rs": {"docs/A.md": 2, "docs/B.md": 1, "docs/C.md": 1}}, True),
            ("a new token appears", {**DOC_PATHS_JSON, "src/new.rs": {"docs/A.md": 1}}, True),
            ("a count shrinks", {**DOC_PATHS_JSON, "src/old.rs": {"docs/A.md": 1, "docs/B.md": 1}}, False),
            ("a token is removed", {"src/old.rs": {"docs/A.md": 2, "docs/B.md": 1}}, False),
            ("the file is emptied", {}, False),
            ("nothing changes", DOC_PATHS_JSON, False),
            ("a doc is renamed", {**DOC_PATHS_JSON, "src/old.rs": {"docs/A2.md": 2, "docs/B.md": 1}}, False),
            ("a doc is renamed and the count grows", {**DOC_PATHS_JSON, "src/old.rs": {"docs/A2.md": 3, "docs/B.md": 1}}, True),
        ]
        for name, data, must_fail in cases:
            with self.subTest(name):
                self.repo.git("checkout", "-q", "-B", "case", self.base)
                self.put(name, DOC_PATHS, json.dumps(data, indent=2))
                code, out = self.run_check()
                self.assertEqual(code, 1 if must_fail else 0, out)
                if must_fail:
                    self.assertIn("Baseline-change", out)
                    self.assertIn(DOC_PATHS, out)

    def test_doc_paths_baseline_growth_with_trailer_passes(self):
        self.put("raise\n\nBaseline-change: first baseline of the doc paths", DOC_PATHS, {"src/new.rs": {"docs/A.md": 1}, **DOC_PATHS_JSON})
        self.assertPasses()

    def test_golden_trailer_does_not_cover_the_doc_paths_baseline(self):
        self.put("raise\n\nGolden-change: x", DOC_PATHS, {**DOC_PATHS_JSON, "src/new.rs": {"docs/A.md": 1}})
        self.assertFails("Baseline-change")

    def test_pattern_baseline_growth_with_trailer_passes(self):
        data = json.loads(json.dumps(PATTERN_JSON))
        data["unwrap"]["src/a.rs"] = 4
        self.put("raise\n\nBaseline-change: a prod unwrap that cannot fail", PATTERN, data)
        self.assertPasses()

    def test_golden_trailer_does_not_cover_the_pattern_baseline(self):
        self.put("raise\n\nGolden-change: x", PATTERN, {**PATTERN_JSON, "unwrap": {"src/a.rs": 9}})
        self.assertFails("Baseline-change")

    def test_each_baseline_file_is_judged_by_itself(self):
        # the size baseline shrinks, the pattern baseline grows in the same commit: the growth needs the trailer
        self.repo.write(BASELINE, json.dumps({**BASE_JSON, "fn_max": 70}))
        self.put("mixed", PATTERN, {**PATTERN_JSON, "unwrap": {"src/a.rs": 9}})
        code, out = self.run_check()
        self.assertEqual(code, 1, out)
        self.assertIn(PATTERN, out)
        self.assertNotIn(f"makes {BASELINE}", out)

    def test_baseline_growth_with_trailer_passes(self):
        data = baseline()
        data["fn_max"] = 100
        self.put("raise\n\nBaseline-change: the limit is wrong", BASELINE, data)
        self.assertPasses()

    def test_golden_trailer_does_not_cover_the_baseline(self):
        self.put("raise\n\nGolden-change: x", BASELINE, {**baseline(), "fn_max": 100})
        self.assertFails("Baseline-change")

    def test_new_baseline_file_with_entries_fails(self):
        self.repo.git("rm", "-q", BASELINE)
        self.repo.commit("remove")
        self.base = self.repo.git("rev-parse", "HEAD")
        self.put("add", BASELINE, baseline())
        self.assertFails("Baseline-change")

    def test_bad_range_is_an_error(self):
        code, out = self.repo.check("nonexistent..HEAD")
        self.assertEqual(code, 2, out)
        code, _ = self.repo.check("HEAD")
        self.assertEqual(code, 2)

    # Merges: a path that equals the content of a parent came with that parent.
    def branch_with(self, name, msg, path, content):
        self.repo.git("checkout", "-q", "-b", name, self.base)
        self.put(msg, path, content)
        self.repo.git("checkout", "-q", "master")

    def test_clean_merge_of_a_trailered_branch_passes(self):
        self.branch_with("topic", "tweak\n\nGolden-change: ok", GOLDEN, '{"a": 1}')
        self.put("on master", "src/m.rs", "fn m() {}")
        self.repo.git("merge", "-q", "--no-ff", "-m", "Merge topic", "topic")
        self.assertPasses()

    def test_clean_merge_does_not_hide_an_untrailered_side_commit(self):
        self.branch_with("topic", "tweak", GOLDEN, '{"a": 1}')
        self.put("on master", "src/m.rs", "fn m() {}")
        self.repo.git("merge", "-q", "--no-ff", "-m", "Merge topic", "topic")
        code, out = self.run_check()
        self.assertEqual(code, 1, out)
        self.assertIn("tweak", out)
        self.assertNotIn("Merge topic", out)

    def test_merging_master_into_a_topic_needs_nothing(self):
        # master has an old golden change without a trailer; the base of the range is after it.
        self.repo.git("checkout", "-q", "-b", "topic", self.base)
        self.put("topic work", "src/t.rs", "fn t() {}")
        self.repo.git("checkout", "-q", "master")
        self.put("old golden change", GOLDEN, '{"old": 1}')
        self.repo.git("checkout", "-q", "topic")
        self.repo.git("merge", "-q", "--no-ff", "-m", "Merge master", "master")
        base = self.repo.git("merge-base", "master", "HEAD")
        code, out = self.repo.check(f"{base}..HEAD")
        self.assertEqual(code, 0, out)

    def conflict_merge(self, merge_message):
        self.branch_with("topic", "topic golden\n\nGolden-change: a", GOLDEN, '{"v": "topic"}')
        self.put("master golden\n\nGolden-change: b", GOLDEN, '{"v": "master"}')
        p = subprocess.run(["git", "merge", "--no-ff", "--no-commit", "topic"], cwd=self.repo.root, env=ENV, capture_output=True, text=True)
        self.assertNotEqual(p.returncode, 0, p.stdout)  # a real conflict
        self.repo.write(GOLDEN, '{"v": "resolved by hand"}')
        self.repo.commit(merge_message)

    def test_conflict_resolution_of_a_golden_file_needs_the_trailer_on_the_merge(self):
        self.conflict_merge("Merge topic")
        self.assertFails("Merge topic")

    def test_conflict_resolution_with_trailer_passes(self):
        self.conflict_merge("Merge topic\n\nGolden-change: both sides edited the text; I kept neither")
        self.assertPasses()


if __name__ == "__main__":
    unittest.main()
