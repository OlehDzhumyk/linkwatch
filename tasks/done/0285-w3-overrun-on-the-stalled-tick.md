---
id: 0285
title: W3: a host stall marks the stalled tick, and an overrun tick is never a network stall
status: done
priority: p1
size: s
depends:
branch:
---

## Why

Audit [docs/audit/collector-analyzer-2026-12.md](../../docs/audit/collector-analyzer-2026-12.md), F3.
The observer must never be blamed on the network.

1. `crates/lw-run/src/tick.rs:34-56` (`note_clock`): `overrun` means "this tick started more than
   1.5 periods after the last tick start". A host stall inside the probe phase of tick N delays
   tick N+1, so N+1 gets the flag and the stalled tick N does not.
2. `crates/lw-core/src/analyze/ingest.rs:288-302` (`record_stall`) skips `own.any()` but not
   `s.overrun`, so a flagged tick with a slow RTT still counts as a network stall.

Fix shape: the tick also measures its own duration (start to end of `join_all`, monotonic). A tick
that ran longer than period × 1.5 (named limit with a reason) is `overrun` itself. Keep the late
start rule for the next tick. `record_stall` ignores overrun ticks (count them as own, as
`self_traffic_stalls` does). Task 0178 (property test of the hold) comes after this task.

Model: Sonnet. Kind: behaviour change (recorded field meaning; old sessions keep the old flag).

## Synthetic reproduction

Period 1000 ms, timeout 900 ms. Tick N starts at t; the process is frozen from t+0.3 s to
t+2.8 s; the gateway 192.0.2.1 reply is read at t+2.8 s with RTT 2500 ms. Tick N+1 starts at
t+3.0 s and is fine. Today: tick N `overrun: false`, one network stall in `stall_events`; tick N+1
`overrun: true`. Wanted: tick N `overrun: true`, no network stall. A unit test can drive
`note_clock` and the new duration rule with fake monotonic values.

## Done when

- [x] The tick that ran long is `overrun`; a test with a fake clock fails on master.
- [x] `record_stall` does not count an overrun tick as a network stall; an ingest table row fails on master.
- [x] The rule and the limit are in CONTRACTS (what `overrun` means); the doc of `Sample.overrun` is updated.
- [x] Golden files unchanged, or each diff entry is explained; CHANGELOG.
- [x] Owned files: crates/lw-run/src/tick.rs, crates/lw-run/src/tick/**, crates/lw-core/src/analyze/ingest.rs, crates/lw-model/src/**, docs/CONTRACTS.md, testdata/golden/**, CHANGELOG.md, tasks/done/0285-*.md

## How to check

`TARGET_VOLUME=lw-target-0285 sh scripts/verify-changed.sh`, then full CI.

## Follow-ups

- Finding 1 (should): freeze below 1.5 periods: task 0301. (fixed e1853e2: task 0301 merged.)
- Nit: no test covers the order of `clock.overrun(...)` and `join_all` in `tick_loop` (tick.rs:98). (dropped, task 0342: `overrun` takes `slowest` from the joined samples, so the order is a data dependency the compiler keeps.)
- Nit: the ingest table is new (no stall table existed); `analyze/tests/host_and_router.rs` has a similar one. (dropped, task 0342: an observation, no work.)
- `tools/size-ratchet.py update` was not run: three baseline entries shrank; record them when a task touches those files. (-> 0341: it rewrites the size baselines; AGENTS.md Size rules keep the rule.)
