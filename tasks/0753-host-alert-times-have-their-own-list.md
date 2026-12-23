---
id: 0753
title: "A flood of events does not push a host alert out of the canary mark"
status: todo
priority: p2
size: s
depends: 0750
branch:
---

## Why

Architecture review 15 (2026-12-23). Proposal of the coordinator. Accepted by the owner, 2026-12-23. Starts after the pause.
The canary mark reads the host alerts from the shared list of the last 2000 events (`crates/lw-live/src/lib.rs`, `crates/lw-run/src/bundle_task.rs`). Many events of one source can push an alert out. Then the bundle can call the run healthy. Not seen in real data: found by reading.

## Done when

- [ ] First a test that is red on master: one host alert, then 2001 other events; the readiness facts must still have the alert.
- [ ] The times of host alerts have their own small list with a bound. The reason for the bound is in the code.
- [ ] If the test is green on master, the finding is wrong: write why in this file and drop the task.

## How to check

Full CI on the CI host.

Files you own: `crates/lw-live/src/**`, `crates/lw-run/src/bundle_task.rs`, `crates/lw-run/src/bundle_task_tests.rs`, `CHANGELOG.md`, `tasks/0753-*.md`
