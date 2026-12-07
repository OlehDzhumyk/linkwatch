---
id: 0343
title: "OverrunHold: sparse late ticks never hide an on-time outage that already shows"
status: todo
priority: p1
size: s
depends: 0339
branch:
---

## Why

Gemini r1 of 0339 (f2 must, f3 should). Both exist on master; 0339 had no behaviour change in scope.
- f2: `OverrunHold` (crates/lw-run/src/tick/overrun.rs:138-167) counts `held_in_row` also when the
  outage already shows on time. On Standard (d = 3, settle = 4, cap = 9) two single late ticks 5 s
  apart inside a long on-time outage reach the cap: the outage turns `host_stalled` (no urgent
  alert) and `outage_since` resets (overrun.rs:190-192). A periodic [STALL, DEAD x 4] keeps it
  `host_stalled` for ever: the host hides a real network outage.
- f3: `PathClassifier::debounce` (crates/lw-core/src/classify.rs:200-203) resets `candidate` on an
  Ok <-> Degraded switch. After STALL x 3, healthy on-time ticks with a Degraded pair stay bad past
  `settle`: RouterProblem without `host_stalled`. It contradicts the overrun.rs:23 doc.

## Done when

- [ ] A late tick inside an outage that already shows on time does not move it to `host_stalled`
      and does not reset `outage_since`; rows for the two-sparse-ticks case and the periodic case,
      each failing on the old code.
- [ ] f3: decide (Opus) whether debounce treats Ok and Degraded as one good class for the candidate;
      a row either way; the overrun.rs doc says what is true.
- [ ] Live loop, full load and `--reclassify` agree (A4 test stays green); golden diff none or explained.
- [ ] Second-family review (observer rule).

## How to check

`TARGET_VOLUME=lw-target-0343 sh scripts/verify-changed.sh`, then full CI; the new rows fail on the old code (Rejects).

## Follow-ups
