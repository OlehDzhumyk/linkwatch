---
id: 0841
title: "A driver reload gives no false \"no scan\" for the last 500 ms"
status: todo
priority: p3
size: s
depends: 0825
branch:
---

## Why

Review of 0825, round 1 (f4). The scan listener looks for a new interface index at most every 500 ms.
A tick that ends between the reload and the look can say "no scan" although the listener is deaf. Two ticks are possible for one reload.
f6 of that review (a name that returns with the same index lost its running scan) is repaired in round 3 of 0825.

## Done when

- [ ] f4: a tick that ends before the listener looked again says "not known", not "no scan" (`ScanWatch::of_tick`). Without a reload each value is the same as before.
- [ ] The limits of 0825 in `docs/LIMITS.md` and in the comments are deleted or corrected.
- [ ] A real reload of the driver on a Linux host with Wi-Fi shows the values of the ticks around it. This needs a yes of the owner for the host. Without it, the report says "not checked".
- [ ] Review of 0825, round 3, f1: in the wait after an open, a heard scan of our own sets `scan_active`, as on the base; `scan_external` stays absent. Also decide the part of our scan after 6 s and the tick that began before the trigger.
- [ ] Round 3, f2: a test fails when `forget_open` also removes the note of our trigger. A test fails when the wait counts from before the open.

## How to check

The tests for f4, each red without the change. No golden file changes.

Files you own: `crates/lw-run/src/scan_watch.rs`, `crates/lw-run/src/wifi_tasks/**`, `docs/LIMITS.md`, `CHANGELOG.md`, `tasks/0841-*.md`
