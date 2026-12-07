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

## Decisions (Opus, 2026-12-07)

- f3: yes, `PathClassifier::debounce` counts `ok` and `degraded` ticks together as one recovery
  when the debounced state is bad; the transition goes to the state of the last tick. Reasons:
  (1) a switch between two good states is no evidence of the outage, so it must not keep the path
  bad; (2) after a host stall it kept the stall past the settle window of the live hold, without
  the stall mark; (3) the analyzer reads the recorded tick states, not the debounced ones, so the
  report is not affected. Not changed: a switch between two bad states still starts the count again
  (`mixed_failures_do_not_reset_wrongly`), and a switch between `ok` and `degraded` while the
  path is good still needs `debounce_ticks` equal ticks. Row:
  `a_recovery_counts_ok_and_degraded_ticks_together`. Done in branch `t3/task-0340-core` (task
  0340). Still open: the `OverrunHold` doc (crates/lw-run/src/tick/overrun.rs, "a switch between
  `Ok` and `Degraded` starts the recovery count again ... known defect") is now false; that
  branch had no lw-run change outside tests.

## Open (0340 r2)

The f2 work of branch `t3/task-0340-on-base` (head 2756886: evidence on time from instant path
states, a refund of the cap count, the alert wait `OverrunHold::unconfirmed`, no mark on
`all_ok`) did not pass review round 2 and is not merged. Reviews:
`reviews/2026-12-07-0340-claude-opus-5-5-r2.md`, `reviews/2026-12-07-0340-gemini-4-neon-r2.md`.

- Opus r2 f1 (must): a late tick while `AllOk` shows opens a window; a real outage
  (`[LATE_OK]` then `[DEAD x 4, STALL]` repeating, d = 3) shows only at the cap with the stall
  mark and never clears. The row passes only by tick alignment. Also on master.
- Opus r2 f2 (should): the unit helper `tick()` sets `instant_fails` from the debounced verdict;
  no unit row has a good instant tick with a bad debounced verdict.
- Opus r2 f3 (nit): a second small `Vec` of instant paths per tick; a buffer could be reused.
- Gemini r2 f1 (must): healthy late ticks while `AllOk` shows fill `held_in_row`; a later real
  outage reaches the cap and stays `host_stalled`, no urgent alert. Also on master.
- Gemini r2 f2 (must): two late ticks in a row (overrun, then the tick after a long run) overwrite
  `refund` with false; `held_in_row` grows by 2 per cycle and a real outage that shows reaches the
  cap (`[LONG, AFTER_LONG, DEAD x 4] x 12`).
- Gemini r2 f3 (must, regression): the instant paths keep our own scan and speed test ticks; a
  failure of our own scan counts as evidence on time during a host stall and gives an urgent
  router alert (master reached the cap).
- Gemini r2 f4 (should): `on_time_tick` returns on a confirmed tick before the cap check and never
  clears the evidence; a blip of one tick near the end of a stall fires an urgent alert.

Design step first: a written state table of OverrunHold with every reviewer sequence as a row, then code.

## How to check

`TARGET_VOLUME=lw-target-0343 sh scripts/verify-changed.sh`, then full CI; the new rows fail on the old code (Rejects).

## Follow-ups
