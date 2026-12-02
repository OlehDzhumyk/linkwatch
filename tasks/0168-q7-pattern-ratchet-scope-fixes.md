---
id: 0168
title: Q7: pattern ratchet scope and regex defects (review)
status: done
priority: p2
size: s
depends: 0167
branch: t3/pattern-ratchet-scope-wall-clock
---

## Why

Opus review 2026-12-02, CONFIRMED, all in `tools/pattern-ratchet.py`:
1. `tail_start` (`:75-86`): `src/web/mod.rs:178` puts `#[cfg(test)]` on `pub async fn serve(`; the
   rest of the file (about 186 prod lines) counts as test code. A prod `.unwrap()` there is not counted;
   the prod `tokio::time::sleep(SHUTDOWN_GRACE)` at `:252` is counted as a test sleep, so the baseline
   entry `test-sleep: src/web/mod.rs: 1` is false. End the tail at the closing brace of the item.
2. `:70-72`: a file included by `#[cfg(test)] mod demo;` in its parent (`src/web/demo.rs`) is test code
   but counts as prod. Read the parent's `mod` lines.
3. `:56`: an imported `sleep` (`use tokio::time::{sleep, timeout};` then `sleep(d).await`) gives 0 hits.
4. `:67` `BLANK_RE`: `let s = r#"a"b"#; let v = x.unwrap(); let t = "z";` blanks from `"#;` to `"z`.
Fix each with a row in `tools/test_pattern_ratchet.py` that fails first. After the fix, run `update`:
baselines for the remaining rules may move; every change of the baseline is explained, a larger
number needs `Baseline-change:`. Do it after 0167 (which rules remain). Model: Sonnet.

## Done when

- [x] Four new test rows fail on the old script; all pass on the new one.
- [x] The baseline is regenerated and each changed entry is explained in the report.
- [x] Full CI passes.

## How to check

`TARGET_VOLUME=lw-target-0168 scripts/ci.sh --docker` passes.
