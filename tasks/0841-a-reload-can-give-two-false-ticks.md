---
id: 0841
title: "A driver reload gives no false \"no scan\" for the last 500 ms"
status: done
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
- [x] Review of 0825, round 3, f1: in the wait after an open, a heard scan of our own sets `scan_active`, as on the base; `scan_external` stays absent. Also decide the part of our scan after 6 s and the tick that began before the trigger.
- [x] Round 3, f2: a test fails when `forget_open` also removes the note of our trigger. A test fails when the wait counts from before the open.

## How to check

The tests for f4, each red without the change. No golden file changes.

Files you own: `crates/lw-run/src/scan_watch.rs`, `crates/lw-run/src/wifi_tasks/**`, `docs/LIMITS.md`, `CHANGELOG.md`, `tasks/0841-*.md`

## Follow-ups

- Our scan that already runs when the group is opened again has no mark after 6 s: its end can be lost in the open, so
  `forget_open` removes it (0825). `docs/LIMITS.md` says it.

Decision for box 3 (the coordinator, 2026-12-26): each tick of our heard scan has `scan_active`, from the tick in which it
starts to its end, also after 6 s. `scan_external` stays absent. This claims less against the network.

Review of 0845, round 1, f3: in the wait after an open, only a scan that is known as ours, and that ran after the open,
counts. A scan of another program that ended at the open was marked as ours.
