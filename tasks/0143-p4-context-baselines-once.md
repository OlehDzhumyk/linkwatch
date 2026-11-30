---
id: 0143
title: P4: context notes sort the whole session once per episode (review of 893adbd..f7b6fa5)
status: done
priority: p1
size: s
depends: 
branch: t3/context-baselines-once-perf
---

## Why

`analyze/stages/context.rs` `signal_note` and `busy_note` compute the session median of the
interface (`median(a.signal…)`, `median(a.busy…)`) for every episode. Each call copies and sorts
all Wi-Fi samples of the session. The value is the same for every episode of that interface.

Failing input: a 7-day session with a Wi-Fi sample every 5 s (about 120 000 samples) and 2 000
episodes: 4 000 sorts of 120 000 values (about 10^10 comparisons) in `finish`. On a Raspberry Pi
this is tens of seconds of CPU for every report, live reload and support pack. The existing perf
test `perf-many` (1 900 episodes) has no Wi-Fi samples, so it does not see it.

L5 (one median) kept this shape; this task removes the repeated work. `lan_baseline` already
shows the pattern: compute once in `annotate`, pass it in.

Also in this file set (same files, no other task touches them): `overlapping()` is a helper of
two stages; it lives in `stages/cross_path.rs` and `context.rs` imports it from there.

Files: `src/analyze/stages/context.rs`, `src/analyze/stages/cross_path.rs`,
`src/analyze/stages/windows.rs`, `src/analyze/perf_tests.rs`.

## Done when

- [x] `annotate` computes the signal and busy median once per interface (a small typed struct,
      not a map of strings) and the notes read it.
- [x] `overlapping()` moves to `stages/windows.rs` (pure move); `cross_path.rs` and `context.rs`
      import it from there.
- [x] `perf-many` (or a new ignored perf test) pushes Wi-Fi station samples with a signal and a
      busy value next to its episodes, and prints the `finish` time.
- [x] The perf test `finish` time on the Docker quick loop (`--release -- --ignored`) is reported
      before and after in the hand-off.
- [x] No golden file changes (the notes are the same).

## How to check

`TARGET_VOLUME=lw-target-<task> scripts/ci.sh --docker` passes. Run the ignored perf tests with
`--release` and report the numbers.
