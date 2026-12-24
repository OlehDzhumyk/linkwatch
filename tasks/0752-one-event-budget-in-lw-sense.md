---
id: 0752
title: "One bound for the rate of events in lw-sense"
status: done
priority: p1
size: s
depends: 
branch: t3/task-0752
---

## Why

Architecture review 15 (2026-12-23). Proposal of the coordinator. Accepted by the owner, 2026-12-23. Starts after the pause.
`rtnl_events/budget.rs` and `sentinels/budget.rs` in `lw-sense` have the same logic, and `managers_task.rs` in `lw-run` has a third version. Task 0668 needs one more. Kind: refactor.

## Done when

- [x] One generic budget in `lw-sense` returns if an event passes and how many were lost. Each caller makes its own gap event.
- [x] The two old files are gone. The rates and the texts of the gap events stay equal (tests of both callers pass without a change).
- [x] The window version of the manager events uses it too, or a comment gives the reason for its 10 minutes.

## How to check

Full CI on the CI host; no golden file changes.

Files you own: `crates/lw-sense/src/rtnl_events.rs`, `crates/lw-sense/src/rtnl_events/**`, `crates/lw-sense/src/sentinels.rs`, `crates/lw-sense/src/sentinels/**`, new `crates/lw-sense/src/budget.rs`, `crates/lw-sense/src/lib.rs`, `crates/lw-run/src/managers_task.rs`, `tasks/0752-*.md`
