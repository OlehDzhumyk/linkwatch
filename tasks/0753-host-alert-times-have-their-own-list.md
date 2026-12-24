---
id: 0753
title: "A flood of events does not push a host alert out of the canary mark"
status: done
priority: p2
size: s
depends: 0750
branch: t3/task-0753
---

## Why

Architecture review 15 (2026-12-23). Proposal of the coordinator. Accepted by the owner, 2026-12-23. Starts after the pause.
The canary mark reads the host alerts from the shared list of the last 2000 events (`crates/lw-live/src/lib.rs`, `crates/lw-run/src/bundle_task.rs`). Many events of one source can push an alert out. Then the bundle can call the run healthy. Not seen in real data: found by reading.

## Done when

- [x] First a test that is red on master: one host alert, then 2001 other events; the readiness facts must still have the alert.
- [x] The times of host alerts have their own small list with a bound. The reason for the bound is in the code.
- [x] If the test is green on master, the finding is wrong: write why in this file and drop the task. (The test was red: the facts had no alert.)

## How to check

Full CI on the CI host.

Files you own: `crates/lw-live/src/**`, `crates/lw-run/src/bundle_task.rs`, `crates/lw-run/src/bundle_task_tests.rs`, `CHANGELOG.md`, `tasks/0753-*.md`

## Follow-ups

- The mark of the Now view and of the outage alert still reads the shared list of 2000 events (`VerdictTrack::read_canary`, `crates/lw-run/src/tick/verdict_track.rs`). A long outage with a flood of events can lose its alert there too. That file is not in this task. Repair: read `LiveSnapshot::host_alerts`, and let `canary_live_tests.rs` write its alerts through the store sink.
