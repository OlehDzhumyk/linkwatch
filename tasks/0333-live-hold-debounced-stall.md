---
id: 0333
title: "Live verdict after a stall: the debounced path states keep the stall after the hold ends"
status: todo
priority: p1
size: s
depends: 0304
branch:
---

## Why

Review of 0304 (Gemini, round 1, f2; pre-existing on master). The path classifier
(`crates/lw-core/src/classify.rs`, `PathClassifier::feed`) feeds the bad states of late
(`overrun`) ticks into the debounce. After 3 or more late bad ticks (default debounce 3) the
debounced state is bad. `OverrunHold` (`crates/lw-run/src/tick/overrun.rs`) holds the verdict only
on late ticks and, since 0304, one tick after them. The next on-time ticks then show the
debounced stall as the live verdict (live status, verdict-change event) for up to `debounce_ticks`
ticks, though the host stall caused it. The alert needs `min_outage_s`, so no alert follows; the
report (analysis) is not affected.

## Done when

- [ ] Decide (Opus): skip late ticks in the bad-state debounce, or hold the verdict for
      `debounce_ticks` on-time ticks after a held late run. A real outage must not stay hidden
      longer than the debounce.
- [ ] A table row fails on master: 3 late bad ticks, then on-time good ticks: no live verdict
      change. Second-family review (observer rule).

## How to check

`TARGET_VOLUME=lw-target-1-0 sh scripts/verify-changed.sh`, then full CI.
