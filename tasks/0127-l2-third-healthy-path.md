---
id: 0127
title: L2: third healthy path (LTE) with WanDown+IspDown: decide and document
status: doing
priority: p2
size: s
depends: 0125
branch: t3/task-0127
---

## Why

A third healthy path (for example LTE) can change `WanDown` plus `IspDown` into `Mixed`. The rule is not decided.

## Done when

- [ ] The rule is written in an ADR. Owner, 2026-12-22: the verdict stays "Mixed"; no behaviour change.
- [ ] A test covers the case; golden diff explained if any.

## How to check

`TARGET_VOLUME=lw-target-<task> scripts/ci.sh --docker` passes. Explain any golden diff entry by entry (ADR 0003).

## Triage (0595, 2026-12-22)

Still open on b841f044: `compared()` in `crates/lw-core/src/classify/cross_path.rs` gives `Mixed` when paths fail at two
layers and a third path is healthy. No ADR names the case. The owner decides the verdict rule first.
