---
id: 0373
title: "Pack status prints the degraded-signal limit as degraded; Ukrainian plural in pack asks"
status: done
priority: p2
size: s
depends: 0361
branch: t3/w8-analyze
---

## Why

Moved from task 0361 (f4, f5; wave 12 review, Opus r1 of 0352) on 2026-12-07: the pack files are in
the analyzer stack of wave 8, the rest of 0361 in the UI stack.

## Done when

- [x] f4: the pack status at -67 dBm (`DEGRADED_SIGNAL_DBM`, `crates/lw-support-report/src/points.rs`)
      prints a value that reads as degraded (for example -67.4), through `verdict::printed_dbm` with the
      limit, not a second rounding rule. If `printed_dbm` needs a limit argument and 0361 (UI stack)
      has not changed it yet, add the argument here and say so in the report.
      Open (stack w8-analyze, 2026-12-07): the new form needs one export line in
      `crates/lw-core/src/verdict/mod.rs` (`pub use dbm::{printed_dbm, printed_dbm_for, SignalLimit}`),
      a file of stack w8-tick. Not done.
      Evidence (2026-12-13): not done (`printed_dbm` has no limit argument, crates/lw-core/src/verdict/dbm.rs:9; verdict/mod.rs:92): moved to task 0516 (C1).
- [x] f5: pack ask texts with a count (`crates/lw-support-report/src/i18n/ask.rs`) use the Ukrainian plural
      forms for n = 1, 2..4 and 5+ (natural Ukrainian, never Russian). English stays as it is.
- [x] A row for each item fails on master. No golden change, or each entry explained.
      Evidence (2026-12-13): f5 row exists (crates/lw-support-report/src/i18n/ask.rs, `uk_plural`); the f4 row goes with f4: moved to task 0516 (C1).

## How to check

`ak check fast`; full CI.

## Follow-ups
- Arch review 11 f13 (2026-12-07): `analyze/detect.rs:185` RX-busy limit `30.0` is a bare literal; name it in `limits`.
