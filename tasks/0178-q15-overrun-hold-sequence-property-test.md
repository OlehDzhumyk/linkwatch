---
id: 0178
title: Q15: property test for the host-stall hold over late and on-time tick sequences
status: dropped
priority: p2
size: s
depends: 0365
branch:
---

## Why

Class "one state machine is fixed again and again, each fix with one hand-made sequence" (task
0158 correct pass, 2026-12-02). `crates/lw-run/src/tick/overrun.rs` (`OverrunHold`) changed for 4 findings:
- task 0141 item 1: the alert after the hold carries an observer mark;
- task 0147: the mark stayed on a real outage after the host recovered;
- task 0153 item 2: one on-time tick cleared the mark, but `verdict_since` kept the start, so 59
  of 60 s of the outage were a stalled host and the alert was urgent;
- task 0169 item 2 (PLAUSIBLE): 4 ticks on time and 1 late never clear the mark.

Highest level: a test with an oracle over all sequences, not over the sequences a review
found. `proptest` is in the workspace (fixed seed in CI, ADR 0008). Start after 0169: its item 2
decides the rule for a pattern of late ticks; this test states the final rule.
Model: Sonnet. Kind: tests; a failure it finds becomes its own task (a verdict rule change needs
the plan-depth rule).

## Done when

- [ ] A proptest generates a sequence of ticks (late or on time, verdict bad or ok) and drives
      `OverrunHold` and the alert timer.
- [ ] Invariant 1: an urgent outage alert is sent only when the outage had at least `min_outage_s`
      seconds of on-time ticks. Invariant 2: a sequence with every tick late never gives an urgent alert.
      Invariant 3: the host-stall mark clears after the rule of 0169 item 2, for any sequence.
- [ ] The test fails on the code before 0153 and before 0147 (show both; use `git show` of the
      old file in a temporary copy, do not commit it).
- [ ] The hand-made rows stay. Full CI passes. No golden change.

## How to check

`TARGET_VOLUME=lw-target-0178 scripts/ci.sh --docker` passes.
Files you own: `crates/lw-run/src/tick/overrun.rs` tests only, `tasks/0178-*.md`.

Note (coordinator 2026-12-07, arch review 8): the property test is part of task 0365; close this task with 0365.

Done in 0365 (2026-12-07): `crates/lw-run/src/tick/verdict_track_props.rs` drives
`VerdictTrack::step` (the hold and the alert timer). Checked: invariant 2 (all late -> no
urgent alert; stronger: no urgent alert from any late or own tick), invariant 3 (`clear_after`
good ticks on time clear the mark after any sequence), and the 0365 invariants. Not done:
invariant 1 as written (`min_outage_s` seconds of on-time ticks before an urgent alert), and
the check against the code before 0153 and 0147 (the hold API changed; old files do not fit
the step). The coordinator decides whether to close this task.

## Dropped

Covered by the property test of task 0365 (verdict_track_props.rs): invariants 2 and 3. Invariant 1 as written and the check on the old code were not done.
