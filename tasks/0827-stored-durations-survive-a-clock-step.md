---
id: 0827
title: "A stored duration is not false after a clock step"
status: doing
priority: p2
size: s
depends: 0824
branch: t3/task-0827
---

## Why

Review of 0824, f7 (`reviews/2026-12-24-0824-*`). `prev_duration_s` of `StateChange` and `VerdictChange`, and `gap_s` of a restart, are differences of the wall clock. When the time service moves the clock, they are false; `prev_duration_s` can be negative. Found by reading, not on a real host. The defect is old.

## Done when

- [ ] A red test first: a state change, a clock step back of 1 h, the next change 10 s later. `prev_duration_s` is 10. If the test is green on the base, write why here and close the task.
- [ ] Durations in one run use the clock that counts the sleep (`lw_clock::boot_ns`). A sleep stays in the duration, as today.
- [ ] `gap_s` of a restart: the process has no older clock value. When the clock step cannot be excluded, the value is absent or has a mark. No negative value.
- [ ] A search for each other stored time difference; one row each in the report, repaired or why it is correct.
- [ ] Without a clock step each value is the same as before. No golden file changes.

## State table

`since`: when the old state began. A `Moment` has the wall time and the boot clock (counts the sleep).

| Case | Stored value | Cause | Test |
|---|---|---|---|
| no clock step | `prev_duration_s` as before | both clocks run together (I4) | `moments::a_clock_step_does_not_change_the_duration_of_a_state` |
| step of 1 h back or forward between two changes (I1) | the boot clock difference | nobody moves the boot clock | same; `duration_tests::a_clock_step_does_not_change_a_stored_duration` |
| H1: the step in the tick of the change | the boot clock difference | one `Moment` for each tick | same tests, rows H1 |
| a sleep of the host (I2) | the sleep is in the value | the boot clock counts it | `a_sleep_stays_in_the_duration`, `a_sleep_stays_in_a_stored_duration` |
| H3: first change of a new process | time since the start of this process | no older value is used, as before | `duration_tests`: the first value is 0.0 |
| H4: replay; or the boot clock is not readable (0) | the wall difference, as before | no boot time on one side | `moments::a_replay_counts_by_the_wall_time`, `a_moment_has_milliseconds_and_knows_a_failed_read` |
| `summary.json` coverage | a step is no time, a sleep is "no data" | first and last tick are `Moment`s | `summary::tests::a_clock_step_is_no_time_without_data_in_summary_json` |
| restart, same boot, no step | `gap_s` as before | the clocks agree within 2 s | `restart_clock::the_gap_of_a_restart_is_true_or_absent` |
| restart, same boot, a step | `gap_s` by the boot clock since the heartbeat | `heartbeat` holds `boot_ns` (new, optional) | same; `an_open_checks_the_gap_against_the_boot_clock` |
| H2: restart after a new boot | `gap_s` by the wall clock; the mark: `prev_boot_id` is not `boot_id` | the boot clock started at 0 | same, rows H2 |
| restart, no heartbeat or boot id not known | by the wall clock; the mark: `prev_boot_id` absent or "unknown" | nothing to check with | same |
| restart, a wall time before the stop, not measurable | absent | a step is proved; never negative, never 0 | same; `restart_gap_counts_from_the_later_of_heartbeat_and_last_line` |
| restart, heartbeat of an older version, CLOCK_MONOTONIC differs | absent | a sleep or a step | same, rows "old heartbeat" |
| restart, same boot, a clock is not readable | absent | a step cannot be excluded | same, last rows |

## How to check

The tests, each red without the change; full CI on the CI host.

Files you own: `crates/lw-core/src/classify.rs`, `crates/lw-core/src/classify/**`, `crates/lw-run/src/**`, `crates/lw-store/src/lib.rs`, `crates/lw-model/src/**`, `docs/LIMITS.md`, `CHANGELOG.md`, `tasks/0827-*.md`
