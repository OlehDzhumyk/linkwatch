---
id: 0396
title: redo of 0371: stall hold proof gate
status: in-progress
priority: p2
size: s
depends: 0371
branch: t3/w15-0371
---

## Why

Task 0371 had review rounds 1 and 2 on an old branch. After the owner approved the spec (N1),
the work was redone on a new branch from master. ak records at most 2 review rounds per task,
so the redo branch gets its review and merge under this id (agent-kit advice, ak task 0199).
The six old musts of 0371 are closed by `ak review verify` against 6d56abdaef89e55dd7ea026f8c532c3c6c651ea9. Gemini r2 f2 is
superseded by the approved spec (§9 Q3: evidence counts from the run start), not fixed code.
Follow-up: add the old must inputs to stall_oracle/named.rs as CI rows (with task 0394).

## Done when

- [ ] t3/w15-0371 merged with a review of its head.
- [ ] Owned files: CHANGELOG.md, crates/lw-run/src/tick.rs, crates/lw-run/src/tick/on_time.rs, crates/lw-run/src/tick/outage_alert.rs, crates/lw-run/src/tick/overrun.rs, crates/lw-run/src/tick/overrun_tests.rs, crates/lw-run/src/tick/paths.rs, crates/lw-run/src/tick/proof_gate.rs, crates/lw-run/src/tick/speedtest_tests.rs, crates/lw-run/src/tick/stall_oracle/base_hold.rs, crates/lw-run/src/tick/stall_oracle/base_step.rs, crates/lw-run/src/tick/stall_oracle/head.rs, crates/lw-run/src/tick/stall_oracle/mod.rs, crates/lw-run/src/tick/stall_oracle/named.rs, crates/lw-run/src/tick/stall_oracle/sweep.rs, crates/lw-run/src/tick/stall_tests.rs, crates/lw-run/src/tick/verdict_input_tests.rs, crates/lw-run/src/tick/verdict_track.rs, crates/lw-run/src/tick/verdict_track_props.rs, docs/ANALYSIS-MAP.md, docs/design/0371-stall-hold.md, tasks/0371-debounced-only-bad-path-under-stall.md

## How to check

The CI on the merged master is green. The review of t3/w15-0371 is recorded for 0396.
