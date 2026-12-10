---
id: 0481
title: "Canary live mark follow-ups (0461 r1): host stall in the outage, readiness at a network-change open, test of the open write"
status: todo
priority: p1
size: s
depends: 0461
branch:
---

## Why

Review reviews/2026-12-10-0461-claude-opus-5-5-r1.md (outcome open, 0 must). The urgent alert and the
daily summary give two different canary marks for one outage after a host stall (f1). A session that a
network change opens takes the readiness of a check that ran on the earlier network (f2).

## Decisions (coordinator, owner may revert)

- f1: the daily rule and the lw-core doc of `Facts::host_stalled` win: any host stall inside the
  outage makes the live mark `not_healthy("host_stalled")`. Change the row of canary_live_tests.rs:141.
- f2: a session that a network change opens writes no readiness at open; the run starts one new check
  (the 0449 repeat path) and writes its level when it ends. Until then the level is unknown.

## Done when

- [ ] f1: the outage facts take `host_stalled` from a stall inside the bad run (crates/lw-run/src/tick/verdict_track.rs:105); test row red on base.
- [ ] f2: the network-change open; one test: GO on network 1, a move to network 2 -> no GO in the new session before its own check ends.
- [ ] f8: a lw-run test: the feed holds NoGo before `run` -> a `Readiness` event right after `Start`, live mark `readiness_no_go`.
- [ ] f3: `read_canary` does not stop early on a backward clock step (filter the ring, or use `mono_ns`); test row.
- [ ] f5: `carried` does not carry the level of an earlier run when a later run's summary is missing; test row.
- [ ] f6: `bundle_task::run_facts` reads `LiveSnapshot::readiness`.
- [x] f7: the doc of `Report.readiness` (crates/lw-core/src/analyze/mod.rs:430) says who fills it (t3/w87-ui).
- [ ] f4 (optional, XS): `remember` reads the missing days again when its entry is new.
- [ ] CHANGELOG `Unreleased`; golden diff none.

## How to check

Full CI on the CI host; local golden check.
