---
id: 0131
title: L6: support-report thresholds duplicated with core (-75 dBm, 150 ms, retry >=60 vs >60)
status: todo
priority: p2
size: s
depends: 0125
branch: 
---

## Why

A rule must live in one place (AGENTS.md). The support report copies thresholds and `>=60` differs from `>60`.

## Done when

- [ ] The thresholds live once in `limits`.
- [ ] The retry comparison is the same everywhere; golden diff explained if any.

## How to check

`TARGET_VOLUME=lw-target-<task> scripts/ci.sh --docker` passes. Explain any golden diff entry by entry (ADR 0003).
