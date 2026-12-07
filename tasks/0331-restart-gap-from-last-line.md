---
id: 0331
title: "A restart gap counts from the last line of the session, not from the last heartbeat"
status: done
priority: p2
size: s
depends: 0308
branch: t3/restart-gap-outage-across-restart
---

## Why

Review of 0308 (Opus, round 2, f10). `testdata/golden/upgrade-v0.13.0`: run 1 wrote its last line
at 10:05:07.120, run 2 started at 10:05:18. The report says "monitor was not running for 18s" and
the blind `monitor_gap` says 18 s were not measured, but 10:05:00-10:05:07 has data. The gap comes
from the heartbeat file (`crates/lw-store/src/lib.rs` `prepare`, `gap_s`), and a heartbeat comes
only every `heartbeat_s` (10 s). So a restart gap is up to `heartbeat_s` too long, and the masking
share is too large.

## Done when

- [x] The gap of a restart is the time from the last line of the session (or the later of the
      heartbeat and the last line) to the start; a table row fails on master.
- [x] The `upgrade-v0.13.0` expect.json changes only in the gap (about 11 s) and the blind share;
      Golden-change trailer with each diff entry explained.
- [x] `docs/CONTRACTS.md` names where the gap comes from.

## How to check

`TARGET_VOLUME=lw-target-1-0 sh scripts/verify-changed.sh`, then full CI.

## Result

- Store (`lw-store` `prepare`): `gap_s` counts from the later of the heartbeat file and the
  `ts` of the line with the highest `seq` among the last lines of the stream files
  (`recover::Recovered::last_ts`; a clock step back does not cut it). A session with lines and
  no heartbeat file now gets a gap too. Rows:
  `restart_gap_counts_from_the_later_of_heartbeat_and_last_line`.
- Reader (`lw-session` `restart_gap`): the stored `gap_s` of older sessions is cut to the time
  since the last sample or event line of the run written before the `start` (by `seq`, not by
  time); a `start` without `gap_s` gets that time. `LiveSession` holds a `start` as it holds the
  hop notes. Rows: `restart_gap::tests`, and the live == load row
  `a_restart_gap_counts_from_the_last_line_before_it_as_in_a_full_load`.
- Golden: `upgrade-v0.13.0` snapshots only: 18 s -> 11 s in `monitor_gaps` and the
  `monitor_gap` blind (share 3.005 -> 1.8164 %). `expect.json` has no gap field, so it does not
  change. A local fixture (not committed) changes the same way.
- Known limit: the web event timeline reads the raw events and shows the stored `gap_s`
  (18 s in `upgrade-v0.13.0`).
- Not changed: the doc comment of `EventKind::Start::gap_s` in `lw-model` (not owned by this
  task) still says "since last heartbeat".
