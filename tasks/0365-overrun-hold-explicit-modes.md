---
id: 0365
title: "OverrunHold: explicit modes and one shared tick step (refactor, no row change)"
status: done
priority: p1
size: m
depends: 0343
branch: t3/task-0365-on-base
---

## Why

Architecture review 8 (2026-12-07, 7/10) f1-f3. `OverrunHold` (`crates/lw-run/src/tick/overrun.rs`)
has 12 mutable fields. Its modes (idle, settling, confirmed, pinned, stalled) exist only as bool
combinations; "confirmed => not settling" and "pinned => stalled" hold only by tracing paths.
Rules 23-30 came as patches in three review rounds. Tasks 0362, 0363 and 0364 change the same
machine next and would add more flags. The wiring hold -> since -> outage_since -> alert_gate ->
decide is copied in `VerdictTrack`, `stall_tests.rs` (`live_on`) and `overrun_tests.rs` (`feed`), so
a change of order in production passes every row.

## Done when

- [x] An explicit `Mode` enum (for example Idle, Settling, Confirmed, Pinned) and a separate stall
      mark type; the invalid combinations cannot be built.
- [x] One `VerdictTrack::step` (no ctx) that production and both test harnesses call.
- [x] `mod table` of `stall_tests.rs` in its own file (696 of 800 lines now).
- [x] The 0178 property test over random late/on-time/own tick sequences checks the invariants
      (no urgent alert while the mark is set; pinned only with the mark; AllOk always ends a pin).
- [x] Every row R1-R29, R6b, R15 unchanged; no golden diff; the module doc points to the task
      table instead of repeating it.
- [x] Second-family review (observer rule): gemini-4-neon r1 approve, 0 findings.

## Transition table (design, 2026-12-07)

The modes of `OverrunHold` and the stall mark. The rules 1-30 and the rows R1-R29 of task 0343
stay; this table only names their states. Values: d = `debounce_ticks`, settle =
`2 * (d - 1)`, cap = `MAX_HELD_OVERRUN_TICKS + settle`, MAX = `MAX_HELD_OVERRUN_TICKS`.

### State

- **Mode** (exactly one): `Idle`; `Settling(h)` (a window is open, `h` held ticks, `h >= 1`);
  `Confirmed(w, l)` (a failing verdict confirmed on time; `w`: weak ticks since the last run of d
  evidence ticks, `l`: a late tick came since that run); `Pinned(mark)` (a failing held layer
  shows with the mark, rule 28).
- **Stall mark**: clear or set. `Pinned` holds the mark itself, so a pin without the mark, and
  `Confirmed` with an open window, cannot be built.
- Counters (not modes): `late_in_row` L, `on_time_in_row` O, `evidence_run` e, `cleared_at`, and
  the alert input `network_evidence`.

### Counters first

- Late tick (rule 1): L += 1; e = 0; in `Confirmed`, l = true; in every other mode, O = 0.
- Tick on time (rules 6-9, 26): L = 0 unless N. E: e += 1, O += 1. G: e = 0, O += 1,
  `Confirmed` -> `Idle`. N: e = 0; O = 0 unless `Confirmed`.
- Tick on time, then (rule 10): mark set and O >= `clear_after` -> mark clear, `cleared_at`, and
  `Pinned` -> `Idle`. Then (rule 11): E, e >= d and `of_tick` failing -> `Confirmed` (from
  `Pinned` the mark stays; a new `Confirmed` starts with w = 0, l = false).

### Late tick

| # | from | condition | to | shown | mark |
|---|---|---|---|---|---|
| L1 | `Pinned` | `of_tick` not `AllOk` | `Pinned` | held | stays |
| L2 | `Pinned` | `of_tick` `AllOk` | `Idle`, then L3-L7 | (L3-L7) | stays |
| L3 | any | L > MAX | `Idle`; O = 0 | `of_tick` | set if `of_tick` failing |
| L4 | `Confirmed(w, l)` | w >= cap | `Pinned`; O = 0 | held | set |
| L5 | `Confirmed(w, l)` | w < cap | `Confirmed(w + 1, true)` | held | stays |
| L6 | `Idle` / `Settling(h)` | h >= cap (`Idle`: h = 0) | held failing: `Pinned`; else `Idle` | held failing: held; else `of_tick` | set if the shown verdict is failing |
| L7 | `Idle` / `Settling(h)` | h < cap | `Settling(h + 1)` | held | stays |

### Tick on time (after the counters, rule 10 and rule 11)

| # | from | condition | to | shown | mark |
|---|---|---|---|---|---|
| T1 | `Pinned` | `of_tick` not `AllOk` | `Pinned` | held | stays |
| T2 | `Pinned` | `of_tick` `AllOk` | `Idle` | `of_tick` | stays |
| T3 | `Confirmed` | `of_tick` `AllOk` (any class, rule 29) | `Idle` | `of_tick` | stays |
| T4 | `Confirmed` | e >= d | `Confirmed(0, false)` (`Idle` if `of_tick` is `Unknown`) | `of_tick` | stays |
| T5 | `Confirmed(w, true)` | e < d, w >= cap | `Pinned`; O = 0 | held | set |
| T6 | `Confirmed(w, l)` | e < d, no T5; layer of `of_tick` = held layer | `Confirmed(w + l, l)` | `of_tick` | stays |
| T7 | `Confirmed(w, l)` | e < d, no T5; another layer | `Confirmed(w + l, l)` | held | stays |
| T8 | `Idle` | - | `Idle` | `of_tick` | stays |
| T9 | `Settling(h)` | O > settle | `Idle` | `of_tick` | stays |
| T10 | `Settling(h)` | O <= settle, `of_tick` `AllOk` | `Settling(h)` | `of_tick` | stays |
| T11 | `Settling(h)` | O <= settle, h >= cap | as L6 | as L6 | as L6 |
| T12 | `Settling(h)` | O <= settle, h < cap | `Settling(h + 1)` | held | stays |

### Alert gate (rules 17, 18)

Mark set: `HostStalled`. Else `Network` only after a tick on time of class E whose mode after the
tick is not `Settling`. Else `Closed`.

## Done (code step, 2026-12-07)

- `Mode` and `StallMark`: `crates/lw-run/src/tick/overrun_mode.rs`; `OverrunHold` keeps 11
  fields (the bools `settling`, `confirmed`, `pinned`, `stalled` and the counters `held_in_row`,
  `weak_in_row`, `late_since_run` are gone into the modes).
- `VerdictTrack::step` (no ctx) returns the live verdict, the layer change and the alert;
  `VerdictTrack::publish` emits them. `tick_loop`, `stall_tests::live_on` and
  `overrun_tests::feed` call `step`. `crates/lw-run/src/tick.rs` changed for the call site.
- `stall_tests/table.rs`: the rows, moved (body unchanged). `stall_tests.rs` 696 -> 410 lines.
- `verdict_track_props.rs`: proptest over random runs of ticks for debounce 1-6 (512 cases):
  no urgent alert with the mark or from a late or own tick; pinned only with the mark; an
  `AllOk` tick ends a pin that was there before it; `clear_after` good ticks on time clear the
  mark. Two breaks on a temporary commit made it fail (the gate ignores the mark; a late
  `AllOk` keeps the pin).
- Not covered: the known defect of task 0363 (`DEAD x5, [STALL, DEAD, OK, DEAD, OK] x10`) has
  no row; this refactor does not change it.

## How to check

`ak ci remote`, then `TARGET_VOLUME=lw-target-local sh scripts/verify-changed.sh`.
