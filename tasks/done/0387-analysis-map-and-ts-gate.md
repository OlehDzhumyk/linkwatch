---
id: 0387
title: ANALYSIS-MAP cites outage_alert and CLOCK_STEP_S; ts_bindings test has a ts feature gate
status: done
priority: p3
size: xs
depends:
branch: t3/w13-tests-on-base
---

## Why

Architecture review 12 f8, f10 (also in the 0353 Follow-ups).
- `docs/ANALYSIS-MAP.md:39` cites `lw-run/src/tick/overrun.rs:decide`; the function is in
  `outage_alert.rs`. The Suspend gap and Clock jump rows say the literal 2.0 s; the code uses `CLOCK_STEP_S`.
- `cargo test -p lw-web --lib` does not compile without `--features ts`: `api/tests/ts_bindings.rs` has
  no `ts` feature gate.

Kind: docs and test gate. Model: Haiku.

## Done when

- [x] ANALYSIS-MAP rows cite the real functions and constants.
- [x] `cargo test -p lw-web --lib` compiles without `--features ts`.

## How to check

Full CI on the CI host.

## Result

`cargo test -p lw-web --lib --no-run` without `ts` passes on the CI host. With the old
`api/tests/mod.rs` it fails (E0599, `export_all` not found).

## Follow-ups

- `docs/ANALYSIS-MAP.md`, the row "Live alert" of the one-path table, also cites
  `lw-run/src/tick/overrun.rs:decide`. The function is in `outage_alert.rs`. The brief of this
  change did not allow an edit of that row.
