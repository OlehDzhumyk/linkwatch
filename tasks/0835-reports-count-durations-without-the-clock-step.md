---
id: 0835
title: "A report does not count a clock step as time"
status: todo
priority: p3
size: m
depends: 0827
branch:
---

## Why

Task 0827 made the stored durations true after a clock step. The readers still subtract the wall times of the lines: episode and incident lengths, `coverage` and `monitor_gaps` of the report, the daily summary (`longest_s`, `monitor_gaps_s`), the evidence bundle. After a clock step these values are false, and the coverage of `summary.json` (boot clock) differs from the report. Found by reading in 0827, not on a real host.

Each line has `mono_ns` (stops in a sleep). The events `clock_jump` and `suspend_gap` hold the step and the sleep. So a reader can calculate the true time inside one run.

## Done when

- [ ] A red test first: a session with a `clock_jump` of 1 h back and of 1 h forward in an episode. The episode length and the coverage of the report are the true time.
- [ ] `summary.json` and the report give the same coverage for this session.
- [ ] A `start` without `gap_s` after a clock step: the reader (`session::restart_gap`) does not fill a false wall time, or says that it is not known.
- [ ] Sessions without a `clock_jump` give the same report. No golden file changes.

## How to check

The tests, each red without the change; `TARGET_VOLUME=lw-target-local sh scripts/verify-changed.sh`; full CI on the CI host.
