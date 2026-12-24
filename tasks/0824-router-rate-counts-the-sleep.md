---
id: 0824
title: "The router rate counts the time that the host slept"
status: in-progress
priority: p2
size: s
depends: 0667
branch: t3/task-0824
---

## Why

Found by the worker of 0667, by reading. The time between two polls of the router counters comes from `Instant` (`crates/lw-router/src/lib.rs`). On Linux this clock stops while the host sleeps. After a sleep the time is too short, so the stored rate is too high. The stored value is wrong, so no later reader can repair it without the raw totals.

## Done when

- [ ] A red test first: two polls with a sleep between them. If the test is green on the base, write why here and close the task.
- [ ] The rate uses the real time between the two polls, or it is absent after a sleep. It is never too high.
- [ ] The report names each other rate that is stored and uses a clock that stops in a sleep (link counters, host counters): repaired in the same way, or why it is correct.
- [ ] Review 0667, f15: the packet totals that can decide the mark `counter_reset` are stored too, or they no longer decide it.
- [ ] macOS and Windows: the report says what their clock does in a sleep.
- [ ] No golden file changes.

## How to check

The tests, each red without the change; full CI on the CI host. No sleep test on the owner's Mac.

Files you own: `crates/lw-router/src/**`, `crates/lw-sense/src/**`, `crates/lw-run/src/counters_task.rs`, `docs/LIMITS.md`, `CHANGELOG.md`, `tasks/0824-*.md`
