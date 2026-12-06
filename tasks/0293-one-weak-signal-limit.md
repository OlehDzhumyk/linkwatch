---
id: 0293
title: "One weak-signal limit and one comparison"
status: todo
priority: p1
size: xs
depends: 0283
branch:
---

## Why

Opus review 7 (2026-12-06, range 640fa34..551be19), architecture must-fix 1, CONFIRMED. `verdict/limits.rs:16` repeats `WEAK_SIGNAL_DBM` of `analyze/attribution/limits.rs:33`. Attribution compares with `<=`, the headline with `<`: at -75 dBm they disagree. Model: Sonnet.

## Done when

- [ ] One constant and one predicate; attribution, verdict and the support pack use it.
- [ ] A test at exactly -75 dBm: attribution and headline agree (fails on Base).
- [ ] CHANGELOG.
- [ ] Owned files: crates/lw-core/src/**, crates/lw-support-report/src/**, testdata/golden/**, CHANGELOG.md, tasks/0293-*.md

## How to check

`TARGET_VOLUME=lw-target-0293 sh scripts/verify-changed.sh`, then full CI.
