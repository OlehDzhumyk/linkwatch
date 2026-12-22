---
id: 0238
title: A7: memory of the analysis stays bounded for sessions longer than 30 days (aggregates instead of per-tick lists)
status: doing
priority: p2
size: m
depends: 0237
branch: t3/task-0238
---

## Why

ROADMAP "Before 1.0" and §9: the RTT lists grow with the number of ticks, so a session longer than
about 30 days has no memory bound (the Pi limit is 256 MB). New per-tick signals make it worse.
Replace the per-tick lists with bounded aggregates (for example a fixed-bucket histogram or a
streaming quantile per hour and per path) where the report needs only medians and percentiles; keep
the result within the stated error, and say the error in docs.

Scenarios: (1) a synthetic 60-day session: peak memory stays under a stated bound (measured by the
perf test). (2) medians and p95 on the golden fixtures stay within the stated error; if a golden
value changes, explain it.

Model: Opus. Kind: preparation (decided by the coordinator for the owner, 2026-12-03).

## Done when

- [ ] A perf test with a 60-day synthetic session shows bounded memory; ROADMAP §9 has the number. Golden diff, if any, explained per entry.
- [ ] (from 0129, merged here) RTT data uses histograms (bounded aggregates), not per-tick vectors.
- [ ] (from 0129) Memory for a 7-day session does not grow with ticks.
- [ ] (from 0129) Medians stay within a stated error; a golden diff is explained entry by entry (ADR 0003).
- [ ] (from 0326 round 3) Phase B of `sixty_day_continuous_session_window_memory` (crates/lw-session/src/analysis_tests/perf_tests.rs:441) compares VmHWM, a high-water mark: after the first open sets the peak, a later open shows only the rise above it (docs/ROADMAP.md §9, 45851827: 2 048 kB for 1.63 M and 1.48 M window lines). Sample RSS per open, or open each window in a fresh process, so the ratio shows the window cost.

## How to check

`TARGET_VOLUME=lw-target-0238 scripts/ci.sh --docker`.
Files you own: `crates/lw-core/src/**`, `crates/lw-session/src/**`, `docs/ROADMAP.md`, `testdata/golden/**`, `CHANGELOG.md`, `tasks/0238-*.md`.
