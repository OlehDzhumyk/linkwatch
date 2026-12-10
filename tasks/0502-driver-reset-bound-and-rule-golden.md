---
id: 0502
title: "Analysis: bound the driver reset dose; a synthetic golden for the suspend, power save and overlap rules"
status: blocked
priority: p1
size: s
depends: 0496
branch: t3/task-0502-driver-reset-bound
---

## Why

Review 0496 r1 (reviews/2026-12-10-0496-claude-opus-5-5.md). f1: a driver reset at resume still
explains a whole long outage (`explains_s: d`, no bound), so a one-path laptop with an ISP outage of
1800 s after resume gets `all_ok_observer` (not a regression, but it defeats the 30 s suspend bound).
f3: no synthetic golden exercises the 4 rules of 0496; synthetic-three-paths passes on the tie rule.
Kind: behaviour fix + test data. Model: Opus.

## Done when

- [ ] f1: the DriverReset dose is bounded (named limit with a reason, for example re-probe plus re-association). Row: one Wi-Fi path, resume, DriverReset for wlo1, `wan_down` 1800 s -> a network incident, not `all_ok_observer`.
- [x] f3: one synthetic golden (generated, no private data) with a resume followed by a long outage, a power save on/off change, and a partial cross-path overlap; or synthetic-three-paths gets one more line incident so it does not depend on the tie rule. Each golden diff entry explained.
- [x] Known limits (0496 r1 f2, f4) are stated in docs/ANALYSIS-MAP.md: a router outage shorter than half of a longer Wi-Fi outage is named by the Wi-Fi episode; a support pack with sessions that overlap in time counts one failure once in the tally and twice in the count line.

Blocked: the report part of f1 is done (lw-core); the live open run origin
(`lw-run/src/tick/open_run.rs`, not in this task's files) still says `observer` past the bound,
and its test `the_live_origin_of_a_driver_reset_is_the_origin_of_the_report` fails (docs/ANALYSIS-MAP.md D18).

## How to check

The f1 row fails on master; `FULL=1 ak ci remote` GREEN; local Docker verify-changed.
