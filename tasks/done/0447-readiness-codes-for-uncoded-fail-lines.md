---
id: 0447
title: Readiness codes for the uncoded FAIL lines of check (interface not present, no IPv4, gateway silent)
status: done
priority: p1
size: s
depends: 0326
branch: t3/w42-0447
---

## Why

Spec docs/design/first-run.md §8 question 3 (owner yes 2026-12-08). Three `FAIL` lines of
`check` have no readiness code (`crates/lw-check/src/preflight_net.rs:47`, `:57`, `:84`), so the
readiness level stays `GO` on a host with a dead path. The 0419 first-run card title and the 0435
canary health mark would then say GO. Model: Sonnet. Kind: behaviour change (check readiness).
Starts after 0326 round 2a merges (it owns lw-config).

## Done when

- [x] Each of the three lines has a code in `RULES` (`crates/lw-config/src/config/risks.rs`) with a level (NO-GO or WARN, stated with a reason per code).
- [x] Test that fails on master: a host with a configured interface that is not present gives a level that is not `GO`.
- [x] `docs/ADVISOR.md` code table, `examples/linkwatch.toml` code list, CHANGELOG.
- [x] No new Verdict, cause or Attribution; golden diff none.

## How to check

Full CI on the CI host.
