---
id: 0296
title: "One SessionRow builder and one primary-path rule for compare and the support pack"
status: dropped
priority: p2
size: s
depends: 0281
branch:
---

## Why

Opus review 7 (2026-12-06, range 640fa34..551be19), architecture should-fix 4, 6; deletion items S3, S4. `points.rs` and `compare.rs` choose the primary interface with two rules, so one session gives a different row for 1 and for 2 sessions. `findings.rs` `quotes_unmeasured_point` is a rule in a surface. Model: Sonnet.

## Done when

- [ ] One builder in the core; the pack calls it.
- [ ] Compare ranks only measured sessions; the pack filter is deleted.
- [ ] A test fails on Base for the differing rows.
- [ ] Owned files: crates/lw-core/src/**, crates/lw-support-report/src/**, testdata/golden/**, CHANGELOG.md, tasks/0296-*.md

## How to check

`TARGET_VOLUME=lw-target-0296 sh scripts/verify-changed.sh`, then full CI.

## Dropped

Merged into 0295 (owner yes, 2026-12-21).
