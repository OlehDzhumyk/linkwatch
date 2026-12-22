---
id: 0128
title: L3: analyze/markdown.rs is formatting: move it to a surface
status: dropped
priority: p2
size: s
depends: 0125
branch: 
---

## Why

Formatting does not belong in the pure core (AGENTS.md, Layers).

## Done when

- [ ] The Markdown formatter lives in a surface crate or module.
- [ ] No golden file changes.

## How to check

`TARGET_VOLUME=lw-target-<task> scripts/ci.sh --docker` passes. Explain any golden diff entry by entry (ADR 0003).

## Dropped

Merged into 0488 (triage 0595, 2026-12-22). Still open on b841f044: `crates/lw-core/src/analyze/markdown.rs` is in the pure core.
