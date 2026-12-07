---
id: 0335
title: "Driver reset window: tick jitter slack for index_change, Other and old alerts"
status: todo
priority: p1
size: s
depends: 0334
branch:
---

## Why

Review of 0334 (Opus, round 2, f2 and f3; review 0305 Gemini f1). The fixed 5 s window
(`DRIVER_RESET_MAX_OFFSET_S`, `crates/lw-core/src/analyze/attribution/candidates.rs`) has no slack
for tick wake jitter at a 5 s tick (Light profile). A reset with cause `index_change`, `other` or no
cause, stamped on the next tick at +5.003 s, gives Network; the same reset with cause `gone` gives
observer. This is false network blame.

## Done when

- [ ] For causes other than `gone`, the window is `max(DRIVER_RESET_MAX_OFFSET_S,
      DRIVER_GONE_MAX_OFFSET_TICKS * tick_s)`; the reason is in the limits doc.
- [ ] A table row fails on master: tick 5 s, offset 5.003 s, cause not gone -> ObserverConfirmed.
      A control row: tick 1 s, offset 6 s -> not observer.
- [ ] Rename `a_gone_alert_is_a_cause_only_within_one_tick_of_the_start` (the limit is 1.5 ticks).
- [ ] `span_near` comment in `stages/facts.rs` names the poll channel-change hint; a test asserts
      that the hint does not contradict a host suspect (0305 Gemini f1, nit).
- [ ] Second-family review (observer rule). docs/INCIDENT-ATTRIBUTION.md window row updated.

## How to check

`TARGET_VOLUME=lw-target-0335 sh scripts/verify-changed.sh`, then full CI.
