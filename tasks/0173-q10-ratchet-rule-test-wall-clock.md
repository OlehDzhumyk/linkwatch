---
id: 0173
title: Q10: pattern ratchet rule for a wall-clock assert in a test
status: todo
priority: p2
size: s
depends: 0168
branch:
---

## Why

Class "a test depends on the wall clock or waits without a bound" (task 0158 correct pass,
2026-12-02). Seen 4 times:
- task 0141 item 5: the permit test used timing; it must drop the handler future directly;
- task 0148: the linear-time redaction test asserted a wall time under 2 s and can fail on a busy host;
- task 0149: the permit test polled in an unbounded `while` loop and hangs instead of failing;
- task 0155 item 3: with a 4 MB gap a quadratic version runs for hours before the 60 s assert.

Highest level that can encode it: a ratchet with a fix message (`tools/pattern-ratchet.py`,
task 0157). Its `test-sleep` rule is the first rule of this class. This task adds the next one. Start after 0168 (it fixes
the test-code scope of the script) and not before 2026-12-16 (workflow freeze; a new check is a
mechanism: the owner agrees first, HANDOFF "Needs owner").
Model: Sonnet. Kind: tooling.

## Done when

- [ ] Rule `test-wall-clock`: `Instant::now()`, `.elapsed()` or `SystemTime::now()` in test scope.
      Fix text: count the work, or run it in a thread and wait a fixed time of 1000 times the
      linear time (the pattern in `support_report/redact/tests.rs`).
- [ ] The `#[ignore]` perf measurements (`src/session/analysis_tests/perf_tests.rs`) are in the
      baseline, not excused by an exception; the baseline is the current count.
- [ ] Rows in `tools/test_pattern_ratchet.py`: count up fails with the fix text, count down passes.
- [ ] The unbounded wait (`loop` or `while` with `.await` and no `timeout`) is a second rule only if
      a regex finds it with no false count on today's tests; if not, write "not encodable" in the
      report and in `docs/process/rules-map.md` (class list).
- [ ] `Baseline-change:` trailer on the commit that creates the entries. Full CI passes.

## How to check

`TARGET_VOLUME=lw-target-0173 scripts/ci.sh --docker` passes.
Files you own: `tools/pattern-ratchet.py`, `tools/pattern-baseline.json`,
`tools/test_pattern_ratchet.py`, `CHANGELOG.md`, `tasks/0173-*.md`.
