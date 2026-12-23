---
id: 0653
title: "Linux: second signal value, USB power faults and pause frames of the cable"
status: dropped
priority: p2
size: m
depends: 0649
branch:
---

## Why

Owner 2026-12-22: collect all possible data first, the analysis comes later. So this task does not wait for a reader. (This replaces "not now" of docs/design/feature-interaction.md, section 8.)
These sources help only some devices, but they cost little.
Owner 2026-12-22: get the maximum from each platform. Source: `docs/design/platform-maximum.md`, L4, L5 and L6 of section 3, task 12 of section 10.

## Done when

- [ ] One branch for each source, in the order L4, L5, L6.
- [ ] A constant or absent value is "missing".
- [ ] Collect only; no golden file changes.
- [ ] The brief has the context list of `docs/process/coordinator.md`. No web UI work.

## How to check

The tests, each red without the change; full CI.

## Dropped

L4 is in 0685, L5 and L6 are in 0686 (owner 2026-12-23).
