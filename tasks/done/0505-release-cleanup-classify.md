---
id: 0505
title: "Release cleanup B: classify and live-run follow-ups"
status: done
priority: p1
size: m
depends: 0503
branch: t3/task-0505-cleanup-classify
---

## Why

Review follow-ups in lw-core classify/analyze and lw-run tick from the 2026-12-10 wave, and the
small 0403/0482 code lines in the same files. Kind: behaviour fix (small) + refactor. Model: Opus.

## Done when

- [x] 0503 r1 f1: `is_recovery` also counts good with good when the state is a mid-run
      `Unknown`; row `o u10 o d o` -> (0 ok), (10 unknown), (13 ok).
- [x] 0503 r1 f2: the hold doc comment and the ANALYSIS-MAP row state the bound (2 x tcp_s).
- [x] 0503 r1 f3: one live wiring test from non-default `Intervals` (tcp_s 30: 30 Unknown ticks keep the state).
- [x] 0502 r1 f1: past the 60 s driver-reset bound the live run keeps `since` at the run start,
      as the report episode; extend `the_live_run_starts_where_the_report_episode_starts` with the 1800 s row.
- [x] 0502 r1 f4: rows at a 5 s tick: 60 s after a reset -> observer, 65 s -> not.
- [x] 0403 f1 + Arch 15 f2: one `IfaceReport::measured()` used by analyze/coverage.rs,
      verdict/single.rs and compare.rs (refactor: no golden change).
- [x] 0482: 0403 r2 f4 paths.rs comment; 0403 r2 f3 on_time own-bad-tick row.
- [x] 0502 r1 f2: known limit D18 in docs/ANALYSIS-MAP.md (live host_fault ignores other failing
      paths); 0502 r1 f5 blank line before "Count".
- [x] Tick each done line in tasks 0403 and 0482: handed to task 0504 (it owns those files); the lines are in report-0505.

## How to check

Red rows on base for f1 items; `FULL=1 ak ci remote` GREEN; local Docker verify-changed (only the
known local-k-a/b diffs).
