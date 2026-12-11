---
id: 0287
title: W5: events carry the observation time and monotonic clock from the sender, not the writer
status: done
priority: p2
size: s
depends: 0237
branch: t3/task-0287
---

## Why

Audit [docs/audit/collector-analyzer-2026-12.md](../../docs/audit/collector-analyzer-2026-12.md), F5.
PLAUSIBLE: the code allows it; the size of the delay depends on the disk.

`crates/lw-store/src/writer.rs:224`: the writer sets `ts: self.now()` and `mono_ns: mono_ns()` when
it writes the line. Samples also carry their tick time `t`; events do not. The writer runs on
`spawn_blocking` with fsync every 5 s, so a slow or full disk delays events by seconds. The events
that need exact time are the host ones (stall, driver reset, carrier loss, clock jump), and they
come when the host is in trouble. `hop::event_first` orders by `mono_ns`, and the windows of 5 s
(`CARRIER_LOSS`, `CLOCK_JUMP`, `DRIVER_RESET_MAX_OFFSET_S`) then miss them.

Fix shape: `Ctx::emit` stamps wall time and `mono_ns` at the call; the store message carries them;
the writer keeps them. Old sessions have no field: keep the writer time (rule of 0237). Measure
the delay first: a test with a writer blocked in fsync for 3 s.

Model: Sonnet. Kind: behaviour change (format: new optional field).

## Synthetic reproduction

The writer is blocked 3 s in fsync (test double). At t=10.2 s the tick emits `CarrierLoss` for
`wlo1`; samples of t=10, 11, 12 s are queued after it. Today: the event line has `ts` ≈ 13.2 s and
a `mono_ns` larger than the samples written before the stall ended; the carrier window may miss
the episode at t=10 s. Wanted: `ts` 10.2 s and the `mono_ns` of the emit call.

## Done when

- [x] Events keep the sender time and `mono_ns`; a writer test with a blocked fsync fails on master.
- [x] Old recorded sessions read as before (golden files unchanged).
- [x] The format rule of 0237 is followed; CONTRACTS names the field; CHANGELOG.
- [x] Owned files: crates/lw-store/src/**, crates/lw-run/src/lib.rs, crates/lw-model/src/**, docs/CONTRACTS.md, CHANGELOG.md, tasks/done/0287-*.md

## How to check

`TARGET_VOLUME=lw-target-0287 sh scripts/verify-changed.sh`, then full CI.

## Notes (lead, 2026-12-06)

- No new field: `Envelope` already has `ts` and `mono_ns`. `StoreHandle::send` stamps them
  (`queued::Queued`), the writer keeps them; the writer's own events (`DroppedRecords`,
  `DiskPressure`) take the stamp of the first record of the batch in work, or the start of the periodic work. No format
  change, so old sessions read as before.
- The test holds the writer thread in the disk check while the clock moves 3 s; it fails when
  the writer stamps the line (mutant checked). Not the fsync itself: the hook is the disk check.
- Known limit: two tasks that send at the same millisecond can queue in the other order, so
  `ts`/`mono_ns` can step back by less than the queue time between neighbouring lines. `seq`
  stays the write order. The analyzer meets such steps from clock steps already; this limit
  was not measured.

## Review (second family) round 1: unsafe; fixed

1. Must 1: a record sent before midnight reached the writer after the idle rotation closed its
   day file, and reopened the file in compression. Fix: `rotate_idle` moves `last_day` to today.
   Test `a_late_record_of_a_rotated_day_goes_to_the_next_day` (mutant checked).
2. Must 2: own events stamped at write time came before older queued records, so the events file
   went back in time (`ByTime` delivers events late). Fix: `Writer::own_at`. Test
   `the_events_file_stays_in_time_order_when_a_late_batch_reports_drops` (mutant checked).
3. Should 3 (CONTRACTS named a private type), nit 4 (doc comment place) fixed; nit 5 (sleeps in
   the test) fixed by the channel gate `HeldDiskCheck` in `tests/late_writer.rs`.

## Review (second family) round 2: unsafe; fixed

1. Must: the periodic work (`Writer::maintain`) still stamped its own events at write time, so
   records sent while a slow disk held it could follow a later `DroppedRecords`. Fix: `maintain`
   stamps its own events with its start time. Test
   `the_events_file_stays_in_time_order_when_the_periodic_work_is_late` (mutant checked).
2. Should (on master before 0287, not fixed here): `recover_session` leaves `last_day` at the
   earlier day when it reopens on a newer day, so a clock step back before the first record can
   reopen a file that `compress_old` compresses. Follow-up in the next lw-store task.
3. Nit: the rotation test can wait one more tick (1 s); still no sleep.
