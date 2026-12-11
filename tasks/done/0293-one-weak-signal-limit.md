---
id: 0293
title: "One weak-signal limit and one comparison"
status: done
priority: p1
size: xs
depends:
branch: t3/implement-task-0293
---

## Why

Opus review 7 (2026-12-06, range 640fa34..551be19), architecture must-fix 1, CONFIRMED. `verdict/limits.rs:16` repeats `WEAK_SIGNAL_DBM` of `analyze/attribution/limits.rs:33`. Attribution compares with `<=`, the headline with `<`: at -75 dBm they disagree. Model: Sonnet.

## Done when

- [x] One constant and one predicate; attribution, verdict, the support pack and the advisor use it. The web UI tone uses the same boundary (-75 dBm is weak).
- [x] A test at exactly -75 dBm: attribution and headline agree (fails on Base); the advisor and one-path blinding have rows at -75 dBm too.
- [x] CHANGELOG.
- [x] Owned files: crates/lw-core/src/**, crates/lw-support-report/src/**, testdata/golden/**, CHANGELOG.md, tasks/done/0293-*.md

## How to check

`TARGET_VOLUME=lw-target-0293 sh scripts/verify-changed.sh`, then full CI.
