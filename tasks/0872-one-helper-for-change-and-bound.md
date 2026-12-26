---
id: 0872
title: "One helper for \"store a change, with a bound\", and one order \"wired path first\""
status: todo
priority: p1
size: s
depends: 0871
branch:
---

## Why

Architecture review 16 (2026-12-26), S1, S2 and nits. The rule "store the first value, then a change, with a bound and a count of what was left out" is written three times; 0669 to 0674 and 0682 need it again. The order "wired path first" is written five times.

## Done when

- [ ] One helper on `lw_sense::budget::Budget`, used by `lw-run/src/reader_state.rs`, `tick/late/keeper.rs` and `observer.rs`. If one helper does not fit all three without a flag, it fits the ones that it fits, and the report says why. `managers_task/rate.rs` stays as it is.
- [ ] One method gives the wired path first. The five copies in `observer.rs`, `background.rs` and `session_choice.rs` are gone.
- [ ] The numbers in `observer.rs` (30) and `background.rs` (500) are named constants with a reason.
- [ ] No stored value and no golden file changes.

## How to check

The tests that exist stay as they are; a table test of the helper (first value, no change, change, over the bound, after the bound).

Files you own: new `crates/lw-run/src/on_change.rs`, `crates/lw-run/src/lib.rs`, `crates/lw-run/src/reader_state.rs`, `crates/lw-run/src/reader_state/**`, `crates/lw-run/src/tick/late/**`, `crates/lw-run/src/tick/late.rs`, `crates/lw-run/src/observer.rs`, `crates/lw-run/src/observer/**`, `crates/lw-run/src/background.rs`, `crates/lw-run/src/session_choice.rs`, `crates/lw-run/src/hot_add.rs`, `tasks/0872-*.md`
