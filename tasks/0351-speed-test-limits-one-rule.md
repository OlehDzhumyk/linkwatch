---
id: 0351
title: "Speed test: name the 45 s load-incident limit and state why it differs from 30 s"
status: todo
priority: p3
size: xs
depends:
branch:
---

## Why

Follow-up of task 0306 (ANALYSIS-MAP DOUBT D7). Attribution lets a speed test explain at most 30 s
(`crates/lw-core/src/analyze/attribution/limits.rs`). The load-incident rule uses a literal 45 s
(`crates/lw-core/src/analyze/mod.rs:156`, `is_load_provoked`). The 45 is not in a `limits` module,
and nothing says why the two values differ.

## Done when

- [ ] The 45 s is a named constant in `analyze/limits.rs` with a reason.
- [ ] The reason states the relation to the 30 s attribution limit; if they must be equal, that is
      a behaviour change: record the decision first and explain each golden diff entry.
- [ ] A boundary row for `is_load_provoked` at the limit.
- [ ] ANALYSIS-MAP row and D7 updated.

## How to check

`TARGET_VOLUME=lw-target-0351 sh scripts/verify-changed.sh`.
