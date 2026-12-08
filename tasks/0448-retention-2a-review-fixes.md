---
id: 0448
title: 0326 round 2a review r1 fixes: cap window, synced signal, ahead flag, reserve order test, open incident test
status: doing
priority: p1
size: s
depends: 0326
branch: t3/w39-0326-2a
---

## Why

## Done when

- [ ] 
- [ ] Owned files: 

## How to check


## Why

Opus review r1 of 0326 round 2a (branch t3/w39-0326-2a, head d6db292f): 1 must, 4 should, 4 nit.
ak allows no third review round on 0326 (two ADR rounds used), so the findings live here.
Review text: .git/handover/review-0326-2a-opus.md (main checkout).

## Done when

- [ ] f1 (must): the age cap counts from the deletions (a rolling 24 h window of reserved age days), not from a boot-time schedule; test: suspect, 2 days at 23 h, none at 24 h.
- [ ] f2: "synced" means the kernel signal of ADR D3 (STA_UNSYNC via adjtimex, or timedatectl/`/run/systemd/timesync/synchronized`), not a pid file or a silent chrony; or ADR 0013 states the weaker signal and the guard that covers it.
- [ ] f3: a second step while `ahead` does not clear the flag early.
- [ ] f4: a test fails when unlink comes before the reserve write.
- [ ] f5: a test proves `StoreHandle::set_open_incident` reaches the pass.
- [ ] f6, f9 (nits) fixed; f7 in round 2b; f8 stated in ADR 0013 with the measured 320 MiB floor.
- [ ] Full CI green.
