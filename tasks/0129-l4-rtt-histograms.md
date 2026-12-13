---
id: 0129
title: L4: RTT histograms instead of per-tick vectors
status: dropped
priority: p2
size: l
depends: 0125
branch: 
---

## Why

Per-tick RTT vectors grow with session length. The Raspberry Pi has `MemoryMax=256M` for a 7-day session.

## Done when

- [ ] RTT data uses histograms.
- [ ] Memory for a 7-day session does not grow with ticks.
- [ ] Medians stay within a stated error; golden diff explained.

## How to check

`TARGET_VOLUME=lw-target-<task> scripts/ci.sh --docker` passes. Explain any golden diff entry by entry (ADR 0003).

## Dropped

Merged into 0238: same goal (bounded RTT data). Its three boxes are in 0238. 0227 now depends on 0238.
