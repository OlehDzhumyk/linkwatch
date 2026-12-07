---
id: 0365
title: "OverrunHold: explicit modes and one shared tick step (refactor, no row change)"
status: todo
priority: p1
size: m
depends: 0343
branch:
---

## Why

Architecture review 8 (2026-12-07, 7/10) f1-f3. `OverrunHold` (`crates/lw-run/src/tick/overrun.rs`)
has 12 mutable fields. Its modes (idle, settling, confirmed, pinned, stalled) exist only as bool
combinations; "confirmed => not settling" and "pinned => stalled" hold only by tracing paths.
Rules 23-30 came as patches in three review rounds. Tasks 0362, 0363 and 0364 change the same
machine next and would add more flags. The wiring hold -> since -> outage_since -> alert_gate ->
decide is copied in `VerdictTrack`, `stall_tests.rs` (`live_on`) and `overrun_tests.rs` (`feed`), so
a change of order in production passes every row.

## Done when

- [ ] An explicit `Mode` enum (for example Idle, Settling, Confirmed, Pinned) and a separate stall
      mark type; the invalid combinations cannot be built.
- [ ] One `VerdictTrack::step` (no ctx) that production and both test harnesses call.
- [ ] `mod table` of `stall_tests.rs` in its own file (696 of 800 lines now).
- [ ] The 0178 property test over random late/on-time/own tick sequences checks the invariants
      (no urgent alert while the mark is set; pinned only with the mark; AllOk always ends a pin).
- [ ] Every row R1-R29, R6b, R15 unchanged; no golden diff; the module doc points to the task
      table instead of repeating it.
- [ ] Second-family review (observer rule).

## How to check

`ak ci remote`, then `TARGET_VOLUME=lw-target-local sh scripts/verify-changed.sh`.
