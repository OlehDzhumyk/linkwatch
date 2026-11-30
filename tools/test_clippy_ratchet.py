#!/usr/bin/env python3
"""Self-test for tools/clippy-ratchet.py. Run: python3 tools/test_clippy_ratchet.py.
Uses temporary source trees and hand-made clippy JSON; it never runs cargo."""
import importlib.util
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent / "clippy-ratchet.py"
spec = importlib.util.spec_from_file_location("clippy_ratchet", SCRIPT)
cr = importlib.util.module_from_spec(spec)
spec.loader.exec_module(cr)

DONE = json.dumps({"reason": "build-finished", "success": True})


def hit(lint, path, line, col=5, primary=True):
    """One clippy message as cargo prints it (only the fields the script reads)."""
    return json.dumps({
        "reason": "compiler-message",
        "message": {
            "code": {"code": lint if "::" in lint else f"clippy::{lint}"},
            "level": "warning",
            "message": "m",
            "rendered": "warning: m\n",
            "spans": [{"file_name": path, "line_start": line, "column_start": col, "is_primary": primary}],
        },
    })


def stream(*hits):
    return "\n".join([*hits, DONE])


MIXED = """\
use std::fmt;                                  // 1
fn live(x: u64) -> u32 {                       // 2
    x as u32                                   // 3
}
fn text() -> &'static str {
    "{ not a block }"
}
#[cfg(test)]
mod tests {
    fn quoted() -> char {
        let _s = r#"} "{" "#;                  // braces in a raw string
        '}'                                    // a char literal
    }
    #[test]
    fn t() { let _ = 1u64 as u32; }            // 15
}
fn after(y: i64) -> u64 {
    y as u64                                   // 18
}
"""


class RegionsTest(unittest.TestCase):
    def test_the_test_module_is_one_region_and_the_rest_is_not(self):
        regions, modules = cr.test_regions(MIXED)
        self.assertEqual(modules, [])
        self.assertEqual(len(regions), 2)  # the module, and the #[test] fn inside it
        inside = lambda line: any(a <= line <= b for a, b in regions)
        self.assertFalse(inside(3))
        self.assertTrue(inside(15))
        self.assertFalse(inside(18), "braces in strings and chars must not move the end of the module")

    def test_lifetimes_and_comments_do_not_break_the_scan(self):
        src = "fn a<'x>(v: &'x str) -> &'x str { v } // #[cfg(test)] in a comment\n#[test]\nfn t() {}\nfn z() {}\n"
        regions, _ = cr.test_regions(src)
        self.assertEqual(regions, [(2, 3)])

    def test_a_test_attribute_with_other_attributes_and_a_where_clause(self):
        src = "#[cfg(test)]\n#[allow(dead_code, reason = \"{\")]\nfn f<T>(x: [T; 2]) -> usize where T: Copy {\n    2\n}\nfn after() {}\n"
        self.assertEqual(cr.test_regions(src)[0], [(1, 5)])

    def test_out_of_line_test_modules_are_named(self):
        regions, modules = cr.test_regions("#[cfg(test)]\nmod tests;\n#[cfg(test)]\nmod demo;\nmod real;\n")
        self.assertEqual(modules, ["tests", "demo"])
        self.assertEqual(len(regions), 2)
        self.assertEqual(cr.module_files("src/web/mod.rs", ["demo"]), ["src/web/demo.rs", "src/web/demo/mod.rs"])
        self.assertEqual(cr.module_files("src/web/api.rs", ["t"]), ["src/web/api/t.rs", "src/web/api/t/mod.rs"])


class CountsTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.baseline = self.root / "baseline.json"
        self.write("src/live.rs", MIXED)
        self.write("src/web/mod.rs", "#[cfg(test)]\nmod demo;\nfn serve() {}\n")
        self.write("src/web/demo.rs", "fn x() {}\n")
        self.write("src/sub/tests.rs", "fn x() {}\n")
        self.write("src/engine_tests.rs", "fn x() {}\n")

    def tearDown(self):
        self.tmp.cleanup()

    def write(self, rel, text):
        p = self.root / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(text, encoding="utf-8")

    def counts(self, *hits):
        return cr.counts(stream(*hits), self.root)

    def test_a_hit_in_live_code_counts(self):
        got = self.counts(hit("cast_possible_truncation", "src/live.rs", 3), hit("unwrap_used", "src/live.rs", 18))
        self.assertEqual(got["cast_possible_truncation"], {"src/live.rs": 1})
        self.assertEqual(got["unwrap_used"], {"src/live.rs": 1})

    def test_test_code_does_not_count(self):
        got = self.counts(
            hit("cast_possible_truncation", "src/live.rs", 15),  # inside #[cfg(test)] mod
            hit("cast_sign_loss", "src/web/demo.rs", 1),  # `#[cfg(test)] mod demo;`
            hit("cast_sign_loss", "src/sub/tests.rs", 1),  # a tests.rs file
            hit("cast_sign_loss", "src/engine_tests.rs", 1),  # a *_tests.rs file
        )
        self.assertEqual(got, {lint: {} for lint in cr.LINTS})

    def test_each_place_counts_once(self):
        # --all-targets reports shared code twice
        got = self.counts(hit("unwrap_used", "src/live.rs", 3), hit("unwrap_used", "src/live.rs", 3))
        self.assertEqual(got["unwrap_used"], {"src/live.rs": 1})
        got = self.counts(hit("unwrap_used", "src/live.rs", 3, col=5), hit("unwrap_used", "src/live.rs", 3, col=20))
        self.assertEqual(got["unwrap_used"], {"src/live.rs": 2})

    def test_other_lints_and_other_places_are_ignored(self):
        got = self.counts(
            hit("cast_lossless", "src/live.rs", 3),  # left out on purpose
            hit("cast_precision_loss", "src/live.rs", 3),  # left out on purpose
            hit("clippy::too_many_lines", "src/live.rs", 2),
            hit("unwrap_used", "/root/.cargo/registry/src/x/lib.rs", 3),  # a dependency
            hit("unwrap_used", "build.rs", 3),
            hit("unwrap_used", "src/live.rs", 3, primary=False),
            hit("dead_code", "src/live.rs", 3),
        )
        self.assertEqual(got, {lint: {} for lint in cr.LINTS})

    def run_mode(self, mode, *hits, rekey=False):
        return cr.run(mode, stream(*hits), self.root, self.baseline, rekey)

    def set_baseline(self, data):
        self.baseline.write_text(json.dumps(data), encoding="utf-8")

    def test_check_passes_on_equal_and_smaller_counts(self):
        self.set_baseline({"unwrap_used": {"src/live.rs": 2}})
        code, lines = self.run_mode("check", hit("unwrap_used", "src/live.rs", 3), hit("unwrap_used", "src/live.rs", 18))
        self.assertEqual(code, 0, lines)
        code, lines = self.run_mode("check", hit("unwrap_used", "src/live.rs", 3))
        self.assertEqual(code, 0, lines)
        self.assertIn("shrank", "\n".join(lines))

    def test_check_fails_on_growth(self):
        self.set_baseline({"unwrap_used": {"src/live.rs": 1}})
        code, lines = self.run_mode("check", hit("unwrap_used", "src/live.rs", 3), hit("unwrap_used", "src/live.rs", 18))
        self.assertEqual(code, 1)
        self.assertIn("grew in src/live.rs", "\n".join(lines))

    def test_check_fails_on_a_new_file_even_with_no_baseline_file(self):
        code, lines = self.run_mode("check", hit("cast_sign_loss", "src/live.rs", 18))
        self.assertEqual(code, 1)
        self.assertIn("new cast_sign_loss in src/live.rs", "\n".join(lines))

    def test_the_same_file_under_another_lint_is_new(self):
        self.set_baseline({"unwrap_used": {"src/live.rs": 5}})
        code, _ = self.run_mode("check", hit("expect_used", "src/live.rs", 3))
        self.assertEqual(code, 1)

    def test_check_without_clippy_json_is_an_error(self):
        self.assertEqual(cr.run("check", "", self.root, self.baseline)[0], 2)
        self.assertEqual(cr.run("check", "cargo: not json\n", self.root, self.baseline)[0], 2)

    def test_update_writes_smaller_counts_and_refuses_growth(self):
        self.set_baseline({"unwrap_used": {"src/live.rs": 2}, "cast_sign_loss": {"src/gone.rs": 1}})
        code, _ = self.run_mode("update", hit("unwrap_used", "src/live.rs", 3))
        self.assertEqual(code, 0)
        self.assertEqual(json.loads(self.baseline.read_text())["unwrap_used"], {"src/live.rs": 1})
        self.assertEqual(json.loads(self.baseline.read_text())["cast_sign_loss"], {})
        code, lines = self.run_mode("update", hit("unwrap_used", "src/live.rs", 3), hit("unwrap_used", "src/live.rs", 18))
        self.assertEqual(code, 1)
        self.assertIn("refused", lines[0])
        self.assertEqual(json.loads(self.baseline.read_text())["unwrap_used"], {"src/live.rs": 1}, "a refused update writes nothing")

    def test_update_rekey_accepts_new_paths(self):
        self.set_baseline({"unwrap_used": {"src/old.rs": 1}})
        code, _ = self.run_mode("update", hit("unwrap_used", "src/live.rs", 3), rekey=True)
        self.assertEqual(code, 0)
        self.assertEqual(json.loads(self.baseline.read_text())["unwrap_used"], {"src/live.rs": 1})


class CliTest(unittest.TestCase):
    def cli(self, *args, stdin=""):
        return subprocess.run([sys.executable, str(SCRIPT), *args], input=stdin, capture_output=True, text=True)

    def test_flags_name_every_lint_as_a_warning_only(self):
        out = self.cli("flags").stdout.split()
        self.assertEqual(out, [part for lint in cr.LINTS for part in ("--force-warn", f"clippy::{lint}")])

    def test_render_hides_the_ratchet_lints_and_the_size_lint(self):
        text = stream(hit("unwrap_used", "src/a.rs", 1), hit("clippy::too_many_lines", "src/a.rs", 1), hit("dead_code", "src/a.rs", 1))
        p = self.cli("render", stdin=text)
        self.assertEqual(p.returncode, 0)
        self.assertEqual(p.stderr.count("warning: m"), 1, "only the unrelated lint is printed")

    def test_unknown_mode_is_an_error(self):
        self.assertEqual(self.cli("nope", stdin="").returncode, 2)

    def test_the_committed_baseline_names_only_known_lints(self):
        data = json.loads(cr.BASELINE.read_text(encoding="utf-8"))
        self.assertEqual(sorted(data), sorted(cr.LINTS))
        for files in data.values():
            for path, n in files.items():
                self.assertTrue((cr.ROOT / path).is_file(), f"{path} is in the baseline but does not exist")
                self.assertGreater(n, 0)


if __name__ == "__main__":
    unittest.main()
