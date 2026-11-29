---
id: 0127
title: L2: third healthy path (LTE) with WanDown+IspDown: decide and document
status: todo
priority: p2
size: s
depends: 0125
branch: 
---

## Why

A third healthy path (for example LTE) can change `WanDown` plus `IspDown` into `Mixed`. The rule is not decided.

## Done when

- [ ] The rule is decided and written in an ADR.
- [ ] A test covers the case; golden diff explained if any.

## How to check

`TARGET_VOLUME=lw-target-<task> scripts/ci.sh --docker` passes. Explain any golden diff entry by entry (ADR 0003).
