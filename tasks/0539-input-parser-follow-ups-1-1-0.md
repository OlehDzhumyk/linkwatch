---
id: 0539
title: Input parser follow-ups from the 1.1.0 second-family review (neon A)
status: todo
priority: p2
size: s
depends:
branch:
---

## Why

Neon review A of v1.0.0..v1.1.0 (2026-12-19, gemini-4-neon): approve, 0 must, 5 should, all CONFIRMED.
Checked and clean: STUN answer parse, salt file, D-Bus value decoding, nl80211 attribute bounds.

## Done when

- [ ] f1: `stun::binding` (`crates/lw-sense/src/probe/stun.rs:84`) stops at its deadline also when valid-looking datagrams arrive without end: the loop checks the deadline each turn. A test: a sender that never stops, `binding` returns `timeout` within `wait` plus a small margin. Fails on master.
- [ ] f2: `st.names` (`crates/lw-run/src/managers_task.rs:299`) does not keep a device name for ever: a renamed or hot-added interface gets its new name; a test with a rename.
- [ ] f3: `handle` (`managers_task.rs:283`) runs the `device_name` call after the rate bound and the `not_seen` check, so a denied or unknown path cannot stall `follow()`.
- [ ] f4: `ScanTracker` (`crates/lw-sense/src/wifi/scan_listen.rs:120`) keeps every closed scan of one tick, not one per `ifindex`.
- [ ] f5: `ScanTracker::own` is consumed on a match (`scan_listen.rs:159`): an external scan within 2 s of our trigger is not marked ours.

## How to check

Full CI on the CI host.
