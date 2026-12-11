---
id: 0132
title: L7: name the thresholds in detect.rs and analyze/mod.rs in limits
status: done
priority: p3
size: s
depends: 0125
branch: t3/w14-cleanup
---

## Why

Unnamed numbers have no reason text (ARCHITECTURE.md, P8).

## Done when

- [x] Each number becomes a named constant in `limits` with a one-line reason.
- [x] No golden file changes.

## How to check

`TARGET_VOLUME=lw-target-<task> scripts/ci.sh --docker` passes. Explain any golden diff entry by entry (ADR 0003).

## Result

- The thresholds of `detect.rs` are constants in `analyze/limits.rs`, each with a reason. Values and
  comparisons did not change. `BUSY_FINDING_PCT` moved there too; `RX_BUSY_FINDING_PCT` (the old
  `rx > 30.0`, arch review 13 f8 / 12 f13) is beside it.
- Equal values with different meanings have their own constant (for example `0.6`:
  `EVENING_PATTERN_SHARE` and `EVENING_SPEED_RATIO`; `4`: `TIMER_MIN_EPISODES` and
  `HOUR_PATTERN_MIN_OUTAGES`).
- `analyze/mod.rs` has no threshold. Its numbers are the length and the positions of the date format
  in `find_date`, and the zero test of `is_zero_u64` / `is_zero_f64`.
- `grep -nE "[^a-zA-Z_][0-9]+\.[0-9]+" crates/lw-core/src/analyze/detect.rs` leaves no threshold:
  - `unwrap_or(0.0)` (lines 21, 317, 336): the value for "no data".
  - `100.0` (lines 112, 224): ratio to percent.
  - `60.0` (lines 68, 225): seconds to minutes.
- Integers that stay in `detect.rs`: tests against `0` ("any at all") and `i.bands.len() >= 2`
  (a comparison needs two bands).

## Follow-ups

- Review r1 f2 (nit): `analyze/limits.rs:140` constants are `pub(crate)`; `pub(in crate::analyze)` is tighter.

- The text of `f_stalls` repeats the defaults of `Opts::stall_gw_ms` and `stall_net_ms`
  ("router > 200 ms or internet > 500 ms"). It is wrong if a caller changes them. A fix changes a
  message, so it is not part of this refactor.
