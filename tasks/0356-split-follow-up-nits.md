---
id: 0356
title: "0341 split nits: a LanTarget struct, narrower pub, no test import in the lw-run root"
status: blocked
priority: p3
size: s
depends: 0341
branch: t3/task-0356-on-base
---

## Why

Opus r1 of 0341 (f1-f3, nits). The splits keep behaviour, but add a tuple alias where two fields
are `String` (a swap compiles), bare `pub` on fields of private structs, and a `#[cfg(test)]` import
in `crates/lw-run/src/lib.rs`.

## Done when

- [x] `LanTarget` (crates/lw-run/src/observer.rs) is a struct with named typed fields.
- [x] Fields of `PackFacts` (lw-support-report facts.rs), `IfaceScan` (lw-check preflight_net.rs) and
      `TickFacts` (lw-run tick/paths.rs) use `pub(crate)`, `pub(super)` or no qualifier.
- [ ] `crates/lw-run/src/lib.rs` has no `#[cfg(test)] use`; tests import from `crate::session_choice`.
- [x] No behaviour change; no test removed; no golden change.
- [ ] Arch review 7 f7: no `#[cfg(test)]` import in `crates/lw-run/src/lib.rs` (also `use lw_session as session`) or `crates/lw-support-report/src/lib.rs` (`use lw_model::msg`).
- [x] Arch review 7 S1: UI callers import from `mac.ts` and `topology.ts`; the `wifi.ts` re-exports are deleted (dist rebuilt).

## How to check

`TARGET_VOLUME=lw-target-0356 sh scripts/verify-changed.sh`.

## Follow-ups

- Open: two `#[cfg(test)]` imports stay in crate roots. Their removal edits test files outside the
  brief's file list. `use lw_session as session`: `crates/lw-run/src/summary/tests.rs`,
  `crates/lw-run/src/tick/hop.rs`. `use lw_model::msg`: `crates/lw-support-report/src/tests/pack_text.rs`
  (task 0352 owns it), `crates/lw-support-report/src/i18n/catalog_tests.rs`.
  The `session_choice` import is removed.
