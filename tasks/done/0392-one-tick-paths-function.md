---
id: 0392
title: One tick-paths function for the loop and the test harnesses; retire the frozen base step
status: done
priority: p3
size: s
depends: 0371
branch: t3/w21-0392
---

## Why

Arch review 13 f4 / S3 and f3 / S1. The per-tick body of `Paths::record` (`tick/paths.rs:57-67`) has three
test copies (`stall_tests.rs:162-172`, `stall_oracle/head.rs:82-93`, `summary/tests.rs:80-87`;
`summary/tests.rs:86` builds `VerdictPath` by hand). After 0371 the frozen base step
(`stall_oracle/base_step.rs`, `base_hold.rs`) has no live twin and will drift. Kind: refactor. Model: Sonnet.

## Done when

- [x] One function in `tick` (classify, `note_link`, `take_part`) that the loop and every harness call.
- [x] base_step/base_hold deleted or replaced by recorded expectations (per 0371 result); oracle keeps P1-P4.
- [x] Review 0394 r1 f1 (nit): assert first_urgent(base) == None for named row C22 (stall_oracle/named.rs:92), or drop the claim in its comment.
- [x] Owned files: crates/lw-run/src/tick/paths.rs, crates/lw-run/src/tick.rs, crates/lw-run/src/tick/stall_tests.rs, crates/lw-run/src/tick/stall_oracle/base_hold.rs, crates/lw-run/src/tick/stall_oracle/base_step.rs, crates/lw-run/src/tick/stall_oracle/head.rs, crates/lw-run/src/tick/stall_oracle/mod.rs, crates/lw-run/src/tick/stall_oracle/named.rs, crates/lw-run/src/tick/stall_oracle/oracle.rs, crates/lw-run/src/tick/stall_oracle/reference.rs, crates/lw-run/src/tick/stall_oracle/shadow.rs, crates/lw-run/src/tick/stall_oracle/sweep.rs, crates/lw-run/src/summary/tests.rs, tasks/done/0392-one-tick-paths-function.md

## How to check

`ak check fast`; full CI; stall_oracle sweeps unchanged.

## Result

- `tick/paths.rs:PathSet::feed` is the one per-tick path step.
- `base_step.rs` and `base_hold.rs` are deleted. `stall_oracle/reference.rs` runs the live hold and
  alert without the proof gate.
- Gone with the copy: the gate rule `KeepWeak`, and the split of the pin event into weak cap and
  settle cap.

## Follow-ups

- `docs/design/0371-stall-hold.md` sections 7 and 8 name the frozen base step B, the "copy" check,
  `paths::take_part` and `KeepWeak`. Add one line there that task 0392 retired them.
