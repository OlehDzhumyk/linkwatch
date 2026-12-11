---
id: 0130
title: L5: classify::median filters NaN but analyzer median_of does not
status: done
priority: p1
size: xs
depends: 0125
branch: t3/stable-episode-order-median-nan
---

## Why

Two median functions differ. A NaN can change a median in the analyzer.

## Done when

- [x] One median function, NaN handled in one place.
- [x] A test with a NaN input fails without the fix.

## How to check

`TARGET_VOLUME=lw-target-<task> scripts/ci.sh --docker` passes. Explain any golden diff entry by entry (ADR 0003).
