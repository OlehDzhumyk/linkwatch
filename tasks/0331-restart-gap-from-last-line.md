---
id: 0331
title: "A restart gap counts from the last line of the session, not from the last heartbeat"
status: todo
priority: p2
size: s
depends: 0308
branch:
---

## Why

Review of 0308 (Opus, round 2, f10). `testdata/golden/upgrade-v0.13.0`: run 1 wrote its last line
at 10:05:07.120, run 2 started at 10:05:18. The report says "monitor was not running for 18s" and
the blind `monitor_gap` says 18 s were not measured, but 10:05:00-10:05:07 has data. The gap comes
from the heartbeat file (`crates/lw-store/src/lib.rs` `prepare`, `gap_s`), and a heartbeat comes
only every `heartbeat_s` (10 s). So a restart gap is up to `heartbeat_s` too long, and the masking
share is too large.

## Done when

- [ ] The gap of a restart is the time from the last line of the session (or the later of the
      heartbeat and the last line) to the start; a table row fails on master.
- [ ] The `upgrade-v0.13.0` expect.json changes only in the gap (about 11 s) and the blind share;
      Golden-change trailer with each diff entry explained.
- [ ] `docs/CONTRACTS.md` names where the gap comes from.

## How to check

`TARGET_VOLUME=lw-target-1-0 sh scripts/verify-changed.sh`, then full CI.
