---
id: 0358
title: "Own traffic bursts do not leave a path degraded for the rest of the loss window"
status: doing
priority: p2
size: s
depends: 0340
branch: t3/w7-evidence
---

## Why

Gemini r1 f6 of 0340 (ANALYSIS-MAP D5). The classifier keeps own-traffic ticks in its 30-tick loss
window (0340 Decision 3: the rule needs `self_traffic_bps`, `self_traffic_pps` and the tick length,
which are analyzer options, not `Classify` keys). Three 2-tick heavy own-traffic bursts with partial
loss, 40 s apart, leave `degraded` on about 23 idle ticks each; the analyzer counts those ticks as
not own, so a 10-minute session gets a network `Degraded` finding for own traffic.

## Done when

- [x] Decide: own-traffic limits become `Classify` keys and the classifier skips those ticks, or the
      analyzer drops degraded ticks within one window after own traffic. Record the decision here.
- [x] A row with the burst input above gives no `Degraded` finding; it fails on the old code.
- [ ] Live, full load and `--reclassify` agree; no golden change, or each entry explained.

## How to check

`TARGET_VOLUME=lw-target-0358 sh scripts/verify-changed.sh`, then full CI.

## Result

Decision: the analyzer side (option 2). Option 1 makes the own-traffic limits `Classify` keys: a
config key change, which the brief does not allow. The analyzer keeps a copy of the classifier's
loss window (`step_loss_window`, `crates/lw-core/src/analyze/ingest/record.rs`; `Opts::window_ticks`
from the session's classifier settings): every tick that the classifier pushes moves it (also a
tick without link; a late tick does not), a new run empties it, and only a heavy own-traffic tick
that the window counts and that lost a probe the window can count (`classify::window_loss`: a
router that never answered ICMP is no loss) starts it again (review r1: Opus f1, f2; gemini-4-neon
f1, f2, f3; review r2 f1). A heavy tick that is `degraded` only by RTT does not start it (known
limit, ANALYSIS-MAP D5). While that tick is in the window, no `degraded` tick counts. Cost: a real loss run
loses up to one window of Degraded time after each such tick; the run before it still counts. The
live path state still shows `degraded` for about 30 s after a burst (ANALYSIS-MAP D5).

Tests: `lw-session` `tests::own_traffic`: `own_traffic_bursts_give_no_degraded_finding_but_idle_loss_does`
(fails on 93c661e with `f_degraded` 12 %) and `a_heavy_tick_outside_the_classifier_window_hides_no_real_loss`
(the review rows with the exact Degraded count; the r1 rows fail on 88a483e, the r2 router rows
on d4a514a; the bad-state row guards `counted`). The agreement table (`tests::agreement`) has the burst
session and compares Degraded ticks per path. Local golden check on 88a483e (coordinator): no
change. The third box stays open until that check runs on the r1 head.

## Follow-ups

