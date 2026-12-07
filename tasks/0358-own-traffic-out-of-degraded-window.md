---
id: 0358
title: "Own traffic bursts do not leave a path degraded for the rest of the loss window"
status: todo
priority: p2
size: s
depends: 0340
branch:
---

## Why

Gemini r1 f6 of 0340 (ANALYSIS-MAP D5). The classifier keeps own-traffic ticks in its 30-tick loss
window (0340 Decision 3: the rule needs `self_traffic_bps`, `self_traffic_pps` and the tick length,
which are analyzer options, not `Classify` keys). Three 2-tick heavy own-traffic bursts with partial
loss, 40 s apart, leave `degraded` on about 23 idle ticks each; the analyzer counts those ticks as
not own, so a 10-minute session gets a network `Degraded` finding for own traffic.

## Done when

- [ ] Decide: own-traffic limits become `Classify` keys and the classifier skips those ticks, or the
      analyzer drops degraded ticks within one window after own traffic. Record the decision here.
- [ ] A row with the burst input above gives no `Degraded` finding; it fails on the old code.
- [ ] Live, full load and `--reclassify` agree; no golden change, or each entry explained.

## How to check

`TARGET_VOLUME=lw-target-0358 sh scripts/verify-changed.sh`, then full CI.

## Follow-ups

