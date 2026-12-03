---
id: 0238
title: A7: memory of the analysis stays bounded for sessions longer than 30 days (aggregates instead of per-tick lists)
status: todo
priority: p2
size: m
depends: 0237
branch:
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

## How to check

`TARGET_VOLUME=lw-target-0238 scripts/ci.sh --docker`.
Files you own: `crates/lw-core/src/**`, `crates/lw-session/src/**`, `docs/ROADMAP.md`, `testdata/golden/**`, `CHANGELOG.md`, `tasks/0238-*.md`.
