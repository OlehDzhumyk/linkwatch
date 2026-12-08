---
id: 0387
title: ANALYSIS-MAP cites outage_alert and CLOCK_STEP_S; ts_bindings test has a ts feature gate
status: todo
priority: p3
size: xs
depends:
branch:
---

## Why

Architecture review 12 f8, f10 (also in the 0353 Follow-ups).
- `docs/ANALYSIS-MAP.md:39` cites `lw-run/src/tick/overrun.rs:decide`; the function is in
  `outage_alert.rs`. The Suspend gap and Clock jump rows say the literal 2.0 s; the code uses `CLOCK_STEP_S`.
- `cargo test -p lw-web --lib` does not compile without `--features ts`: `api/tests/ts_bindings.rs` has
  no `ts` feature gate.

Kind: docs and test gate. Model: Haiku.

## Done when

- [ ] ANALYSIS-MAP rows cite the real functions and constants.
- [ ] `cargo test -p lw-web --lib` compiles without `--features ts`.

## How to check

Full CI on the CI host.
