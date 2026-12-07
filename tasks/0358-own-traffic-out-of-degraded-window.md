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
config key change, which the brief does not allow. The analyzer counts the ticks that enter the
loss window since the last heavy own-traffic tick (a late tick does not enter it, as in the
classifier) and drops every `degraded` tick while that count is below `Classify::window_ticks`
(`SelfTraffic::in_window`, `crates/lw-core/src/analyze/ingest/record.rs`; `Opts::window_ticks`
from the session's classifier settings). Cost: a real loss run loses up to one window of Degraded
time after each burst; the run before the burst still counts. A new run restarts the classifier
window, but the analyzer count goes on: at most one window after a restart is dropped too.

Test: `lw-session` `tests::own_traffic` (the burst input gives no finding, fails on 93c661e with
`f_degraded` 12 %; idle loss and a real run with a burst at its end still give it). The agreement
table (`tests::agreement`) has the burst session and compares Degraded ticks per path.
Committed golden fixtures: no change (CI green at 15a5763). The third box stays open until the
local golden check (`testdata/golden/local-*`, coordinator) shows no change or explains each.

## Follow-ups

