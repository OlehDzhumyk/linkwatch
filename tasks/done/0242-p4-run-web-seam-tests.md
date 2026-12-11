---
id: 0242
title: P4: before the release: tests of the run-web seam (start, shutdown order, busy port) and the CLI report commands
status: done
priority: p1
size: s
depends: 
branch: t3/implement-brief-0242
---

## Why

Fable's self-review of 0213: no test covers `run` with `StartFrontend`, the shutdown order, a busy
web port (FAILURE-SCENARIOS E3: the monitor keeps running), or the commands in `src/cli/reports.rs`.

Scenarios: (1) the web port is taken: the monitor runs and logs once. (2) shutdown: the store flushes
before the web stops. (3) `analyze`, `compare`, `support-report` on a synthetic fixture give the
expected first lines.

Model: Sonnet. Kind: preparation (decided by the coordinator for the owner, 2026-12-03).

## Done when

- [x] Tests for scenarios 1-3 fail on a scratch break (shown) and pass. Full CI passes.

## How to check

`TARGET_VOLUME=lw-target-0242 scripts/ci.sh --docker`.
Files you own: `src/cli/**`, `crates/lw-run/src/**` (tests only), `crates/lw-web/src/**` (tests only), `tasks/done/0242-*.md`.
