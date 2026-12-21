---
id: 0112
title: G11: UI gates (Biome, knip, dist size budget)
status: dropped
priority: p3
size: s
depends: 
branch: 
---

## Why

The web UI has no lint, no dead-code check and no size limit.

## Done when

- [ ] Biome runs in CI.
- [ ] knip finds no unused files or exports.
- [ ] A size budget fails CI when `dist` grows over it.

## How to check

From the repo root: `npm ci --ignore-scripts && npm run check && npm run build`; the new gates pass.

## Dropped

Tooling that ak replaces (owner yes, 2026-12-21).
