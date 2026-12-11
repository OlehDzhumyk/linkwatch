---
id: 0448
title: 0326 round 2a review r1 fixes: cap window, synced signal, ahead flag, reserve order test, open incident test
status: done
priority: p1
size: s
depends: 0326
branch: t3/w39-0326-2a
---

## Why

Opus review r1 of 0326 round 2a (branch t3/w39-0326-2a, head d6db292f): 1 must, 4 should, 4 nit.
ak allows no third review round on 0326 (two ADR rounds used), so the findings live here.
Review text: .git/handover/review-0326-2a-opus.md (main checkout).

## Done when

- [x] f1 (must): the age cap counts from the deletions (a rolling 24 h window of reserved age days), not from a boot-time schedule; test: suspect, 2 days at 23 h, none at 24 h.
- [x] f2: "synced" means the kernel signal of ADR D3 (STA_UNSYNC via adjtimex, or timedatectl/`/run/systemd/timesync/synchronized`), not a pid file or a silent chrony; or ADR 0013 states the weaker signal and the guard that covers it.
- [x] f3: a second step while `ahead` does not clear the flag early.
- [x] f4: a test fails when unlink comes before the reserve write.
- [x] f5: a test proves `StoreHandle::set_open_incident` reaches the pass.
- [x] f6, f9 (nits) fixed; f7 in round 2b; f8 stated in ADR 0013 with the measured 320 MiB floor.
- [x] Full CI green.
- [x] Owned files: the 0326 round 2a brief, plus `crates/lw-sense/src/host.rs` (not changed),
  `docs/adr/0013-continuous-mode-retention-and-daily-summaries.md`, this file.

## How to check

The RED probe and the full CI on the CI host (report of round 2).

Done on t3/w39-0326-2a (2026-12-08). f2: no safe adjtimex wrapper exists, so
`crates/lw-store/src/retention/sync.rs` counts only timesyncd's `synchronized` file or a chrony
tracking answer that says synced; ADR 0013 D3 guard 2 states it and the guard for the gap.
f7 (`OPEN_INCIDENT_AFTER` into `crates/lw-run/src/tick/limits.rs`) waits for round 2b.
