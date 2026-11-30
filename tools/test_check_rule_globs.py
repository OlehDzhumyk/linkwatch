#!/usr/bin/env python3
"""Self-test for tools/check-rule-globs.py. Run: python3 tools/test_check_rule_globs.py.
Builds a fake tree (src/, crates/ and rules/) in a temporary folder."""
import importlib.util
import tempfile
import unittest
from pathlib import Path

spec = importlib.util.spec_from_file_location("crg", Path(__file__).resolve().parent / "check-rule-globs.py")
crg = importlib.util.module_from_spec(spec)
spec.loader.exec_module(crg)

CORE = ["crates/lw-model/src/lib.rs", "crates/lw-model/src/model/tests.rs", "crates/lw-core/src/lib.rs",
        "crates/lw-core/src/analyze/mod.rs", "crates/lw-core/src/analyze/stages/facts.rs",
        "crates/lw-core/src/analyze/tests/case.rs", "src/session/mod.rs"]
ALL = ["crates/lw-model/src/**", "crates/lw-core/src/**"]
TESTS = ["**/tests/**"]
RULES = {
    "core-no-clock": (ALL, TESTS),
    "core-no-fs": (ALL, TESTS),
}


def rule_text(rid, files, ignores):
    lines = [f"# {rid}", f"id: {rid}", "language: rust", "files:"] + [f'  - "{g}"' for g in files]
    return "\n".join(lines + ["ignores:"] + [f"  - {g}" for g in ignores] + ["rule:", "  kind: x", ""])


class RuleGlobsTest(unittest.TestCase):
    def tree(self, files=CORE, rules=None):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        for f in files:
            (root / f).parent.mkdir(parents=True, exist_ok=True)
            (root / f).write_text("", encoding="utf-8")
        (root / "rules").mkdir()
        for rid, (fs, ig) in (RULES if rules is None else rules).items():
            (root / "rules" / f"{rid}.yml").write_text(rule_text(rid, fs, ig), encoding="utf-8")
        return crg.problems(root)[0]

    def test_complete_rules_pass(self):
        self.assertEqual(self.tree(), [])

    def test_globs_are_ast_grep_globs(self):
        self.assertTrue(crg.matches("src/analyze/stages/facts.rs", ["src/{analyze,x}/*.rs"]))  # * crosses /
        self.assertFalse(crg.matches("src/analyze/mod.rs", ["src/analyze/*/**"]))

    def test_rule_that_matches_no_file_fails(self):
        rules = {**RULES, "core-no-env": (["crates/lw-sense/src/**"], TESTS)}
        self.assertIn("core-no-env: its `files` globs match no file", "\n".join(self.tree(rules=rules)))

    def test_glob_that_matches_nothing_is_only_listed(self):
        rules = {**RULES, "core-no-clock": (ALL + ["crates/lw-later/src/**"], TESTS)}
        self.assertEqual(self.tree(rules=rules), [])

    def test_moved_core_crate_fails(self):
        out = "\n".join(self.tree(files=[f for f in CORE if not f.startswith("crates/lw-core/")]))
        self.assertIn("core crate lw-core has no file", out)
        out = "\n".join(self.tree(files=[f for f in CORE if not f.startswith("crates/lw-model/")]))
        self.assertIn("core crate lw-model has no file", out)

    def test_core_file_missed_by_a_rule_fails(self):
        rules = {**RULES, "core-no-clock": (["crates/lw-model/src/**"], TESTS)}
        out = "\n".join(self.tree(rules=rules))
        self.assertIn("crates/lw-core/src/lib.rs: not checked by core-no-clock", out)
        self.assertNotIn("model/tests.rs", out)
        rules = {**RULES, "core-no-fs": (ALL, TESTS + ["crates/lw-core/src/analyze/stages/facts.rs"])}
        self.assertIn("stages/facts.rs: not checked by core-no-fs", "\n".join(self.tree(rules=rules)))

    def test_test_files_and_other_crates_need_no_rule(self):
        out = "\n".join(self.tree())
        self.assertNotIn("tests/case.rs", out)
        self.assertNotIn("session", out)


if __name__ == "__main__":
    unittest.main()
