---
id: 0827
title: "A stored duration is not false after a clock step"
status: done
priority: p2
size: s
depends: 0824
branch: t3/task-0827
---

## Why

Review of 0824, f7 (`reviews/2026-12-24-0824-*`). `prev_duration_s` of `StateChange` and `VerdictChange`, and `gap_s` of a restart, are differences of the wall clock. When the time service moves the clock, they are false; `prev_duration_s` can be negative. Found by reading, not on a real host. The defect is old.

## Done when

- [x] A red test first: a state change, a clock step back of 1 h, the next change 10 s later. `prev_duration_s` is 10. If the test is green on the base, write why here and close the task.
- [x] Durations in one run use the clock that counts the sleep (`lw_clock::boot_ns`). A sleep stays in the duration, as today.
- [x] `gap_s` of a restart: the process has no older clock value. When the clock step cannot be excluded, the value is absent or has a mark. No negative value.
- [x] A search for each other stored time difference; one row each in the report, repaired or why it is correct.
- [x] Without a clock step each value is the same as before. No golden file changes.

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
| restart, same boot, a step, the last sign is the heartbeat | `gap_s` by the boot clock | `heartbeat` holds `boot_ns` (new, optional) | same, rows "heartbeat last" |
| restart, same boot, a step before the last line | `gap_s` by the wall clock since the line | wall and monotonic clock agree since the line | same, rows "step ..., line" |
| restart, same boot, a step after the last line, no sleep | `gap_s` by the monotonic clock since the line | the clock did not stand still | same, rows "line, step ..." |
| restart, same boot, a step and a sleep, the clocks do not agree since the line | absent | a line has no boot clock: nobody can tell the sleep from the step | same, rows "sleep, line, step ..." |
| H2: restart after a new boot | `gap_s` by the wall clock; the mark: `prev_boot_id` is not `boot_id`, `gap_unchecked` in a bundle | the boot clock started at 0 | `a_gap_that_nobody_can_check_is_the_wall_time_or_absent`, `a_bundle_says_when_the_gap_of_a_restart_is_not_checked` |
| restart, no heartbeat or boot id not known | by the wall clock; the mark: `prev_boot_id` absent or "unknown" | nothing to check with | same |
| restart, a wall time before the stop, not measurable | absent | a step is proved; never negative, never 0 | same; `restart_gap_counts_from_the_later_of_heartbeat_and_last_line` |
| restart, heartbeat of an older version, CLOCK_MONOTONIC differs | absent; by the monotonic clock when the host never slept | a sleep or a step | `the_gap_of_a_restart_is_true_or_absent`, columns 2 and 3 |
| restart, same boot, the boot clock is not readable | by the wall clock when the monotonic clock agrees, else absent | a step cannot be excluded | `a_boot_clock_that_is_not_readable_proves_no_step` |

## How to check

The tests, each red without the change; full CI on the CI host.

Files you own: `crates/lw-core/src/classify.rs`, `crates/lw-core/src/classify/**`, `crates/lw-run/src/**`, `crates/lw-store/src/lib.rs`, `crates/lw-model/src/**`, `docs/LIMITS.md`, `CHANGELOG.md`, `tasks/0827-*.md`
