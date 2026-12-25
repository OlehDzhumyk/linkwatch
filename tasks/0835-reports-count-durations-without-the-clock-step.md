---
id: 0835
title: "A report does not count a clock step as time"
status: todo
priority: p3
size: m
depends: 0827, 0787
branch:
---

## Why

Task 0827 made the stored durations true after a clock step. The readers still subtract the wall times of the lines: episode and incident lengths, `coverage` and `monitor_gaps` of the report, the daily summary (`longest_s`, `monitor_gaps_s`), the evidence bundle. After a clock step these values are false, and the coverage of `summary.json` (boot clock) differs from the report. Found by reading in 0827, not on a real host.

Each line has `mono_ns` (stops in a sleep). The events `clock_jump` and `suspend_gap` hold the step and the sleep. So a reader can calculate the true time inside one run.

## Done when

- [ ] A red test first: a session with a `clock_jump` of 1 h back and of 1 h forward in an episode. The episode length and the coverage of the report are the true time.
- [ ] `summary.json` and the report give the same coverage for this session.
- [ ] The daily summary of this session has the true time: `longest_s`, `bad_s` and `monitor_gaps_s`.
- [ ] `monitor_gaps` of the report has the true length of each gap. After a step back of 1 h, a gap of 60 s does not lie on the measured time of the run before and does not touch an old outage there. (Before 0827 the stored gap was 0, so the report named none.)
- [ ] The evidence bundle of an incident with a `clock_jump` has the true durations, or it says that they are not known.
- [ ] A `start` without `gap_s` after a clock step: the reader (`session::restart_gap`) does not fill a false wall time, or says that it is not known.
- [ ] Sessions without a `clock_jump` give the same report. No golden file changes.

## How to check

The tests, each red without the change; `TARGET_VOLUME=lw-target-local sh scripts/verify-changed.sh`; full CI on the CI host.
