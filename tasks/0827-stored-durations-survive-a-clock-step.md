---
id: 0827
title: "A stored duration is not false after a clock step"
status: todo
priority: p2
size: s
depends: 0824
branch:
---

## Why

Review of 0824, f7 (`reviews/2026-12-24-0824-*`). `prev_duration_s` of `StateChange` and `VerdictChange`, and `gap_s` of a restart, are differences of the wall clock. When the time service moves the clock, they are false; `prev_duration_s` can be negative. Found by reading, not on a real host. The defect is old.

## Done when

- [ ] A red test first: a state change, a clock step back of 1 h, the next change 10 s later. `prev_duration_s` is 10. If the test is green on the base, write why here and close the task.
- [ ] Durations in one run use the clock that counts the sleep (`lw_clock::boot_ns`). A sleep stays in the duration, as today.
- [ ] `gap_s` of a restart: the process has no older clock value. When the clock step cannot be excluded, the value is absent or has a mark. No negative value.
- [ ] A search for each other stored time difference; one row each in the report, repaired or why it is correct.
- [ ] Without a clock step each value is the same as before. No golden file changes.

## How to check

The tests, each red without the change; full CI on the CI host.

Files you own: `crates/lw-core/src/classify.rs`, `crates/lw-core/src/classify/**`, `crates/lw-run/src/**`, `crates/lw-store/src/lib.rs`, `crates/lw-model/src/**`, `docs/LIMITS.md`, `CHANGELOG.md`, `tasks/0827-*.md`
