---
id: 0132
title: L7: name the thresholds in detect.rs and analyze/mod.rs in limits
status: todo
priority: p3
size: s
depends: 0125
branch: 
---

## Why

Unnamed numbers have no reason text (ARCHITECTURE.md, P8).

## Done when

- [ ] Each number becomes a named constant in `limits` with a one-line reason.
- [ ] No golden file changes.

## How to check

`TARGET_VOLUME=lw-target-<task> scripts/ci.sh --docker` passes. Explain any golden diff entry by entry (ADR 0003).
