---
id: 0339
title: "Follow-ups of 0333: flapping after a stall, cap trade-off, proof and rows"
status: done
priority: p2
size: s
depends: 0333
branch: t3/implement-task-0339
---

## Why

Review of 0333 (Opus round 2, f2-f7). None blocked the merge.

## Done when

- [x] 0333 f2: the overrun.rs doc no longer says a stall shows on no tick after the window; on-time
      flapping (STALL x3 then [OK, OK, DEAD]) keeps the classifier bad, as on master. Decide (Opus)
      whether PathClassifier needs a flap rule; a row either way.
- [x] 0333 f3, f4: record in the 0333 Decisions (or fix) that the cap can mark a real on-time outage
      host_stalled when late and on-time ticks alternate, and that a broken stall can reach the cap.
- [x] 0333 f5, f6: tight proof pair in the Decisions; a row STALL x d, DEAD x (d-1), OK x d that
      fails with settle = 2d-3.
- [x] 0333 f7: check whether late ticks with partial loss can cross degraded_loss_pct.
- [x] 0336 Gemini r2 f6: a row for a stale unclosed episode (a failing path goes no-link while the
      report end advances) that fails if the is_stale filter in `open_outage_start` is dropped.

## Decisions

In the 0333 task file, section "Decisions of the follow-up (task 0339)": no flap rule (f2); the
cap trade-offs kept (f3, f4); the tight proof pair, only for `d <= MAX_HELD_OVERRUN_TICKS` (f5,
f6); late ticks with partial loss cross `degraded_loss_pct`, a known limit (f7). The stale
unclosed episode row is in `analyze/tests/open_outage.rs` (0336 Gemini r2 f6).

## How to check

`TARGET_VOLUME=lw-target-0339 sh scripts/verify-changed.sh`, then full CI.
