---
id: 0841
title: "A driver reload gives no false \"no scan\" for the last 500 ms"
status: blocked
priority: p3
size: s
depends: 0825
branch: t3/task-0845
---

## Why

Review of 0825, round 1 (f4). The scan listener looks for a new interface index at most every 500 ms.
A tick that ends between the reload and the look can say "no scan" although the listener is deaf. Two ticks are possible for one reload.
f6 of that review (a name that returns with the same index lost its running scan) is repaired in round 3 of 0825.

## Done when

- [x] f4: a tick that ends before the listener looked again says "not known", not "no scan" (`ScanWatch::of_tick`). Without a reload each value is the same as before.
- [x] The limits of 0825 in `docs/LIMITS.md` and in the comments are deleted or corrected.
- [ ] Review of 0825, round 3, f1: in the wait after an open, a heard scan of our own sets `scan_active`, as on the base; `scan_external` stays absent. Also decide the part of our scan after 6 s and the tick that began before the trigger.
- [x] Round 3, f2: a test fails when `forget_open` also removes the note of our trigger. A test fails when the wait counts from before the open.

## How to check

The tests for f4, each red without the change. No golden file changes.

Files you own: `crates/lw-run/src/scan_watch.rs`, `crates/lw-run/src/wifi_tasks/**`, `docs/LIMITS.md`, `CHANGELOG.md`, `tasks/0841-*.md`

## Follow-ups

- Open: the box "Review of 0825, round 3, f1". `TickFacts::stamp` (`crates/lw-run/src/tick/paths.rs`) makes `scan_active` and
  `scan_external` from one value, which cannot say "a scan of ours runs, and another program is not known". This file and
  `crates/lw-run/src/busy_channel/own_scan.rs` (`scan_between`) are not in the list of files.
- Proposal: `TickScans` gets the names with a scan of ours that was heard after the open, and `stamp` sets `scan_active` for
  them. `scan_external` stays absent. Our scan then counts from the tick in which it starts to its end, also after 6 s: this
  claims less, because these seconds are no evidence against the network.
