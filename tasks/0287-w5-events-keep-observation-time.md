---
id: 0287
title: W5: events carry the observation time and monotonic clock from the sender, not the writer
status: todo
priority: p2
size: s
depends: 0237
branch:
---

## Why

Audit [docs/audit/collector-analyzer-2026-12.md](../docs/audit/collector-analyzer-2026-12.md), F5.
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

- [ ] Events keep the sender time and `mono_ns`; a writer test with a blocked fsync fails on master.
- [ ] Old recorded sessions read as before (golden files unchanged).
- [ ] The format rule of 0237 is followed; CONTRACTS names the field; CHANGELOG.
- [ ] Owned files: crates/lw-store/src/**, crates/lw-run/src/lib.rs, crates/lw-model/src/**, docs/CONTRACTS.md, CHANGELOG.md, tasks/0287-*.md

## How to check

`TARGET_VOLUME=lw-target-0287 sh scripts/verify-changed.sh`, then full CI.
