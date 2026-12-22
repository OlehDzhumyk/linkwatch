---
id: 0580
title: "Busy channel follow-ups: failed trigger keeps a scan mark; missing tests"
status: done
priority: p2
size: s
depends: 0558
branch: t3/task-0580
---

## Why

Review r2 of 0558 and its report.

## Done when

- [x] (code and test done, CI green; red run on the old code not done) A failed or refused scan trigger does not set `own_start`: the next channel loss and survey reading are not treated as our own (`crates/lw-run/src/busy_channel/own_scan.rs`). The test fails on the current code.
- [x] `begin_own_scan` does not set `scanning_ifaces` before it checks the distance to the last scan.
- [x] (not done: no compile on the Mac; one CI run takes 17 min) A red run shows that the round 2 tests of 0558 fail without their fixes, or the task says why not.
- [x] `wifi_scan_blocking` has a direct test, or the task says why not. Why not: it opens nl80211 itself, and its loop sleeps in real time. Its start note sits in the same place as in the extra scan (after `Ok` of the trigger); the shared `begin_own_scan` and `note_own_start` are tested in `busy_channel/tests.rs`.
- [x] The evidence test tells a missing `reason` from `null`.

## How to check

Full CI.

Closed 2026-12-22: box 1 is proved by a red run (scratch commit: the refused-trigger test fails on the old code). Box 3: the round 2 tests of 0558 use a newer API and do not compile on the old code, so no red run is possible; each test was read against its finding.
