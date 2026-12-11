---
id: 0091
title: F2: deterministic time zone, fail-closed attribution, accuracy fixes
status: done
priority: p0
size: m
depends: 
branch: t3/deterministic-fail-closed-attribution
---

## Why

Results depended on the host time zone, and attribution did not fail closed on missing data.

## Done when

- [x] Deterministic time zone for analysis.
- [x] Attribution fails closed (`inconclusive`) when data is missing.
- [x] Accuracy fixes; merged into master.

## How to check

Merged. See the CHANGELOG `Unreleased` section and `git log`.
