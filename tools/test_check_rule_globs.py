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

CORE = ["crates/lw-model/src/lib.rs", "crates/lw-model/src/model/tests.rs", "src/classify.rs", "src/compare.rs", "src/analyze/mod.rs", "src/verdict/mod.rs",
        "src/analyze/engine.rs", "src/analyze/stages/mod.rs", "src/analyze/stages/facts.rs",
        "src/analyze/tests/case.rs", "src/session/mod.rs"]
ALL = ["crates/lw-model/src/**", "src/classify.rs", "src/compare.rs", "src/{analyze,verdict}/**"]
TESTS = ["**/tests/**"]
DIRS = "src/{analyze,classify,compare,verdict}"
ROOT_CORE = ["src/classify.rs", "src/compare.rs", "src/{analyze,verdict}/**"]
RULES = {
    "core-no-clock": (ALL, TESTS),
    "core-no-upward-import": (ROOT_CORE, TESTS + ["src/compare.rs"]),
    "core-no-upward-import-debt-compare": (["src/compare.rs"], TESTS),
    "core-no-upward-import-super1": (["src/classify.rs", "src/compare.rs", f"{DIRS}/mod.rs"], TESTS),
    "core-no-upward-import-super2": ([f"{DIRS}/**"], TESTS + [f"{DIRS}/mod.rs", f"{DIRS}/*/**"]),
    "core-no-upward-import-super2-mod": ([f"{DIRS}/*/mod.rs"], TESTS + [f"{DIRS}/*/*/**"]),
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
        rules = {**RULES, "core-no-fs": (["crates/lw-core/src/**"], TESTS)}
        self.assertIn("core-no-fs: its `files` globs match no file", "\n".join(self.tree(rules=rules)))

    def test_moved_core_module_fails(self):
        out = "\n".join(self.tree(files=[f for f in CORE if f != "src/classify.rs"]))
        self.assertIn("core module classify has no file", out)
        out = "\n".join(self.tree(files=[f for f in CORE if not f.startswith("crates/")]))
        self.assertIn("core crate lw-model has no file", out)

    def test_core_crate_file_missed_by_a_purity_rule_fails(self):
        rules = {**RULES, "core-no-clock": (ROOT_CORE, TESTS)}
        out = "\n".join(self.tree(rules=rules))
        self.assertIn("crates/lw-model/src/lib.rs: not checked by core-no-clock", out)
        self.assertNotIn("model/tests.rs", out)
        self.assertNotIn("lib.rs: not checked by core-no-upward-import", "\n".join(self.tree()))

    def test_core_file_missed_by_a_purity_rule_fails(self):
        rules = {**RULES, "core-no-clock": (ALL, TESTS + ["src/analyze/engine.rs"])}
        self.assertIn("src/analyze/engine.rs: not checked by core-no-clock", "\n".join(self.tree(rules=rules)))

    def test_debt_file_without_its_rule_fails(self):
        rules = {k: v for k, v in RULES.items() if k != "core-no-upward-import-debt-compare"}
        self.assertIn("src/compare.rs: not checked by core-no-upward-import", "\n".join(self.tree(rules=rules)))

    def test_depth_gaps_fail(self):
        no_mod = {k: v for k, v in RULES.items() if k != "core-no-upward-import-super2-mod"}
        self.assertIn("src/analyze/stages/mod.rs: two levels", "\n".join(self.tree(rules=no_mod)))
        rules = {**RULES, "core-no-upward-import-super1": (["src/classify.rs", "src/compare.rs"], TESTS)}
        self.assertIn("src/analyze/mod.rs: one level", "\n".join(self.tree(rules=rules)))

    def test_test_files_and_other_modules_need_no_rule(self):
        out = "\n".join(self.tree())
        self.assertNotIn("tests/case.rs", out)
        self.assertNotIn("session", out)


if __name__ == "__main__":
    unittest.main()
