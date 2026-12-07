---
id: 0333
title: "Live verdict after a stall: the debounced path states keep the stall after the hold ends"
status: doing
priority: p1
size: s
depends: 0304
branch: t3/task-0333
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

## Decisions (Opus, 2026-12-07)

- Hold the live verdict after a held late run (`OverrunHold`), not skip late ticks in the
  classifier. Reasons: (1) `PathClassifier::feed` is shared with `--reclassify`; a skip there
  changes the recorded transitions of the report path. (2) When every tick is late, the hold ends
  after `MAX_HELD_OVERRUN_TICKS` and shows the debounced states; with late ticks skipped they
  never turn bad, so a real outage stays hidden for the whole stall. (3) The rule stays in one
  place, the hold.
- The rule: a held late tick arms a settle window of `debounce_ticks - 1` on-time ticks. In the
  window the held verdict stays. A late tick in the window does not arm it again; the count goes
  on over on-time ticks only, as a debounce that skips late ticks would count them. The first
  on-time tick after the window shows the verdict of the tick and disarms the window.
- Bound: the debounced states drop a stall of late ticks after `debounce_ticks` good on-time
  ticks, so the window covers it. A real outage on on-time ticks shows on the
  `debounce_ticks`-th on-time tick, as a new outage needs anyway. Between two windows one on-time
  tick is shown, so the hold cannot hide an outage longer than that.
- Late ticks past the hold (stall mark) are shown as before and disarm the window.

## How to check

`TARGET_VOLUME=lw-target-1-0 sh scripts/verify-changed.sh`, then full CI.
