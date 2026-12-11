---
id: 0241
title: P3: before the release: perf tests after S1 match or beat ROADMAP §9
status: done
priority: p1
size: s
depends: 
branch: t3/road-to-1-0
---

## Why

Fable's self-review of 0213: the perf tests are `#[ignore]` and were not run after S1. Run
`cargo test --release perf_tests -- --ignored --nocapture --test-threads=1` in Docker, compare with
ROADMAP §9 (7 days, 2 paths), and update the table. A regression over 20 % blocks the release.

Scenarios: (1) load of 7 days: time and VmHWM within 20 % of §9. (2) live refresh of 5 minutes:
within 20 %.

Model: Sonnet. Kind: preparation (decided by the coordinator for the owner, 2026-12-03).

## Done when

- [x] Numbers in ROADMAP §9 with the commit; no regression over 20 %, or a task for it.

## Result (2026-12-06, 1.0 lead)

A/B in Docker, 6 alternating rounds, `21980bb` against `cdb18d1`: load +10 %, parse +7 %,
memory -23 %, live refresh equal; perf-many equal. No regression over 20 %. Not measured: a thin-LTO
build (the VM lacks memory) and a Raspberry Pi (RELEASE-1.0 D2). Logs were local only.

## How to check

`TARGET_VOLUME=lw-target-0241 scripts/ci.sh --docker`.
Files you own: `docs/ROADMAP.md`, `crates/lw-session/src/analysis_tests/perf_tests.rs` (only if the test needs a path fix), `tasks/done/0241-*.md`.
