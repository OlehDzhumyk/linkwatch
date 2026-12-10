---
id: 0481
title: "Canary live mark follow-ups (0461 r1): host stall in the outage, readiness at a network-change open, test of the open write"
status: done
priority: p1
size: s
depends: 0461
branch: t3/w86-batch3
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

- f1 (worker): `VerdictTrack` keeps `stalled_in_outage` (set on a tick with the stall mark while the
  bad run goes on, cleared when it ends). A stall that starts before the outage and goes on into it
  counts (the daily `stalled_in` counts the mark at the outage start too); a stall between two
  outages counts for neither.
- f2 (worker): the binary gives `RunOpts::new_check` (`Runner::new_check`): a run of its own after
  the run that goes on now; a run that times out gives no level. The session ignores the feed until
  its own check ends (a run that ends first began on the network before), then reads it as before.
  A session switch with no network change still writes the newest level at open.
- r1 f1 (worker): `Process::level_stale` is set on a network change and cleared when an own check
  ends with a level. While it is set, no session writes the level at open (also a switch and the
  fallback after a failed switch); each such session starts its own check. A timed-out own check
  keeps it set.
- r1 f3 (worker): `own_run` takes the level from the `JoinHandle` of its own run (`Published`),
  not from the shared feed, so a late write of a run before is never its answer.
- f2 hard case (NO-GO at start, Wi-Fi comes up without a network change): the session keeps NO-GO
  (safe direction: blames no one); a check on target fill is a follow-up.
- f5 (worker): carry only the summary of the day before the first day with data. A session has
  data on every day (a continue comes within 12 h), so a missing summary of that day gives unknown.

## Done when

- [x] f1: the outage facts take `host_stalled` from a stall inside the bad run (crates/lw-run/src/tick/verdict_track.rs:105); test row red on base.
- [x] f2: the network-change open; one test: GO on network 1, a move to network 2 -> no GO in the new session before its own check ends.
- [x] f8: a lw-run test: the feed holds NoGo before `run` -> a `Readiness` event right after `Start`, live mark `readiness_no_go`.
- [x] f3: `read_canary` does not stop early on a backward clock step (filter the ring, or use `mono_ns`); test row.
- [x] f5: `carried` does not carry the level of an earlier run when a later run's summary is missing; test row.
- [x] f6: `bundle_task::run_facts` reads `LiveSnapshot::readiness`.
- [x] r1 f1: a switch after a network change writes no level of the network before; test rows: switch before the own check ends, own check timed out then a switch.
- [x] r1 f3: a timed-out own run gives no late level of a run before; test row.
- [x] CHANGELOG `Unreleased`; golden diff none.

## Moved out

- f7: the doc of `Report.readiness` (crates/lw-core/src/analyze/mod.rs:430) says who fills it. Done in the UI batch (t3/w87-ui, merged d08046f4).
- f4 (optional, XS): `remember` reads the missing days again when its entry is new. Not done in batch 3: the daily builds are serial, so the race cannot occur now. A follow-up.

## How to check

Full CI on the CI host; local golden check.
