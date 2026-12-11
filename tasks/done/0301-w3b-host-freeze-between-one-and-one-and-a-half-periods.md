---
id: 0301
title: W3b: a host freeze shorter than 1.5 periods is still counted as a network stall
status: done
priority: p1
size: s
depends: 0285
branch: t3/implement-task-0286-on-base
---

## Why

Review of task 0285 (finding 1). A tick counts as `overrun` only above 1.5 periods. Period 1000 ms,
timeout 900 ms: the process freezes from t+0.05 s to t+1.30 s, the gateway reply is read with RTT
about 1290 ms. The tick lasted 1.3 s, so it is not overrun, and `stall_events` gets one network
stall. An RTT above the probe timeout cannot happen on a responsive host, so the observer is the
cause. Also in `crates/lw-run/src/tick/overrun.rs`: the alert text says "started its ticks late";
a tick that ran long is overrun too.

Fix shape: in `tick_loop` also mark `overrun` when any RTT of the tick is above `probe_timeout_ms`.
Add a tick-level test for a 1.3 s freeze. Update CONTRACTS and CHANGELOG. Model: Opus (observer
trust). Kind: behaviour change; golden files must not change, or each diff entry is explained.

## Done when

- [x] A tick with an RTT above the probe timeout is `overrun`; a test with a 1.3 s freeze fails on master.
- [x] The alert text in `overrun.rs` names both causes (late start, long run).
- [x] CONTRACTS and CHANGELOG state the rule.
- [x] Owned files: crates/lw-run/src/tick.rs, crates/lw-run/src/tick/**, docs/CONTRACTS.md, CHANGELOG.md, tasks/done/0301-*.md (also the one-line doc of `Sample.overrun` in lw-model and its ts binding; owned by the 0286 brief)

## How to check

`TARGET_VOLUME=lw-target-0301 sh scripts/verify-changed.sh`, then full CI.
