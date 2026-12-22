---
id: 0593
title: "Scan trigger: a refused trigger leaves the own-trigger time in the scan watch"
status: done
priority: p2
size: s
depends: 0580
branch: t3/task-0593
---

## Why

Review of 0580 (Opus, 2026-12-21), f1. In `crates/lw-run/src/scan_watch.rs`, `own_trigger` sets the own-trigger time before `trigger_scan`. If `trigger_scan` returns an error, the time stays. A foreign scan start within 2 s is then seen as ours. Task 0580 fixed the same kind of defect in `busy_channel/own_scan.rs` only.

## Done when

- [x] A refused trigger leaves no own-trigger time in the scan watch (undo on `Err`).
- [x] A test: refused trigger, then a foreign scan start within 2 s is reported as external. It fails on the current code.
- [x] Open from 0580 (red-run report, 2026-12-21): the three changed asserts in `busy_channel/tests.rs` and `a_scan_keeps_the_announced_load_of_an_access_point` pass on old code. State in the task note that they guard the new API, or make them fail on old code. A direct test of `wifi_scan_blocking`, or a line that says why not.
- [x] Owned files: `crates/lw-run/src/scan_watch.rs`, `crates/lw-run/src/scan_watch/**`, `crates/lw-run/src/busy_channel/**`, `CHANGELOG.md`

## How to check

Full CI.

Model: Sonnet. Owner-only file: no.

## Notes (2026-12-22)

- Box 1: an error code of the kernel, or a trigger that was not sent, undoes the note, also for a start that already counted as ours. EBUSY is not a failure of the trigger: another scan runs, and `trigger_own_scan` returns `Ok` after the undo. Without an answer the note stays: the scan can run, and the 2 s window ends the note.
- Box 3: the three changed places in `busy_channel/tests.rs` and `a_scan_keeps_the_announced_load_of_an_access_point` guard the new API of 0580 and the exact record. They do not show the 0580 defect.
- Box 3: `wifi_scan_blocking` has no direct test. It opens the nl80211 socket itself and waits 30 s and 6 s in real time. Its steps `begin_own_scan`, `trigger_own_scan` and `note_own_start` have tests.
- `Nl80211::trigger_scan` (EBUSY as success) is removed. The preflight check calls `start_scan` and takes EBUSY as success itself.
- Box 4: the brief added `wifi_tasks.rs` and `crates/lw-sense/src/wifi/**` to the owned files.
