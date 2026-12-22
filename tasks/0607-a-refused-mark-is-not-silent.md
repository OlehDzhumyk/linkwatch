---
id: 0607
title: "A mark that is refused or lost is not silent"
status: done
priority: p2
size: s
depends: 0598
branch: t3/task-0607
---

## Why

Taken out of task 0598 (from 0482, 0428 r1 f7), because the result channel of `mark` belonged to task 0523 then.
A user who sends a mark and gets no error must find it in the event list.

## Done when

- [x] A mark that the store queue refuses gives a warning in the journal and an error to the sender.
- [x] A mark that waits for its trigger survives a restart of the mark task, or the event list says that it is lost.
- [x] The doc of `lost` names each cause: over the rate bound, device name not known, sender not known (`crates/lw-model/src/manager_event.rs:45`, `:144`) (0598r r2 n1). The module doc of `crates/lw-sense/src/managers/mod.rs` has one sentence about a flood of signals before the first owner answer (n2).
- [x] Owned files: `crates/lw-run/src/mark_intake/**`, `crates/lw-run/src/mark_intake.rs`, `crates/lw-model/src/manager_event.rs`, `crates/lw-sense/src/managers/mod.rs`, `crates/lw-store/src/**`, `src/cli/mark.rs`, `src/cli/mark/**`, `src/web/ui/src/api/ManagerEvent.ts` (generated), `docs/design/canary-mark-and-stats.md`, `docs/LIMITS.md`, `CHANGELOG.md`, `tasks/0607-*.md`

## How to check

Full CI on the CI host. Rejects: the store queue is full, and `linkwatch mark` ends with exit code 0.
