---
id: 0346
title: "Shared limits in lw-model; drop the lw-router -> lw-core edge; advice text from the constant"
status: done
priority: p2
size: s
depends:
branch: t3/task-0346-implementation
---

## Why

Architecture review 6 (2026-12-07) f1, f6, f7. `lw-router` (a frozen extension) depends on
`lw-core` for one predicate: `use lw_core::limits::is_weak_signal` (`crates/lw-router/src/advice.rs:6`).
The advice text writes the boundary again as the literal "-75 dBm" (`advice.rs:93`). The advisor
also keeps its own busy-channel (`> 60.0`, `advice.rs:145`) and bufferbloat (`> 80.0` ms,
`advice.rs:259`) values without a name or a reason (ANALYSIS-MAP D2). Refactor: no behaviour change.

## Done when

- [x] `WEAK_SIGNAL_DBM` and `is_weak_signal` live in `lw_model::limits`; `lw_core::limits`
      re-exports them (`pub use`), so core callers do not change.
- [x] `crates/lw-router/Cargo.toml` has no `lw-core` dependency; the `clippy.toml` layer rule and
      `docs/ARCHITECTURE.md` §3.0 row of `lw-router` say so.
- [x] The advice text takes the dBm value from the constant, not a literal; a test fails when the
      constant changes and the text does not.
- [x] The advisor busy (60 %) and bufferbloat (80 ms) values are named constants in `lw-router`
      with a reason why they differ from the analyzer (busy 70 %); values unchanged (frozen
      extension; arch review 6 f7).
- [x] No golden change.

## How to check

`TARGET_VOLUME=lw-target-0346 sh scripts/verify-changed.sh`, then full CI; `cargo tree -p lw-router`
shows no `lw-core`.
