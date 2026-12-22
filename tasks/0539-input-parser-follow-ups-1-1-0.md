---
id: 0539
title: Input parser follow-ups from the 1.1.0 second-family review (neon A)
status: done
priority: p2
size: s
depends:
branch: t3/task-0593
---

## Why

Neon review A of v1.0.0..v1.1.0 (2026-12-19, gemini-4-neon): approve, 0 must, 5 should, all CONFIRMED.
Checked and clean: STUN answer parse, salt file, D-Bus value decoding, nl80211 attribute bounds.

## Done when

- [x] f1: `stun::binding` (`crates/lw-sense/src/probe/stun.rs:84`) stops at its deadline also when valid-looking datagrams arrive without end: the loop checks the deadline each turn. A test: a sender that never stops, `binding` returns `timeout` within `wait` plus a small margin. Fails on master.
- [x] f2: `st.names` (`crates/lw-run/src/managers_task.rs:299`) does not keep a device name for ever: a renamed or hot-added interface gets its new name; a test with a rename.
- [x] f3: `handle` (`managers_task.rs:283`) runs the `device_name` call after the rate bound and the `not_seen` check, so a denied or unknown path cannot stall `follow()`. (Note: not by the `not_seen` check, see Notes.)
- [x] f4: `ScanTracker` (`crates/lw-sense/src/wifi/scan_listen.rs:120`) keeps every closed scan of one tick, not one per `ifindex`.
- [x] f5: `ScanTracker::own` is consumed on a match (`scan_listen.rs:159`): an external scan within 2 s of our trigger is not marked ours.

## How to check

Full CI on the CI host.

## Notes (2026-12-22)

- f1: the test uses a fake socket that always has a datagram, and a datagram count, not a wall clock.
- f2: a kept name holds only while the kernel gives the interface index of its lookup. If the kernel does not know the name, the name is asked again after 10 s (`NAME_UNSURE`). The answer "no name" is kept for 10 s too, and each other name for 10 minutes. After that a name is only too old: it is used while no lookup works, if the kernel has the same interface with this name.
- f3: the lookup does not look at `not_seen`. The `permission` mark comes from `Peer.Ping`, and a bus policy can refuse it and allow the lookup (NetworkManager), so that check would lose each event. The bounds are: 60 stored events, 5 failed lookups in a row, and 20 s of lookups in one 10-minute window.
- f5: only the first start after our trigger is ours.
