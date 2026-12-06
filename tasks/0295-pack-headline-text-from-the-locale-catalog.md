---
id: 0295
title: "Delete the hand copy of Ukrainian headlines in the support pack"
status: todo
priority: p2
size: s
depends: 0283, 0294
branch:
---

## Why

Opus review 7 (2026-12-06, range 640fa34..551be19), deletion item S1. `lw-support-report/src/i18n/headline.rs` copies every UK `vc.*` sentence; `catalog.rs` `uk()` + `fill()` give the same text. Also S6: the core omits the `inconclusive` argument when the count is 0, so `headline.rs` and `report.ts` drop their copies of that rule. Model: Sonnet.

## Done when

- [ ] The match arms and their mirror test are deleted; pack text is unchanged.
- [ ] The inconclusive-count rule is in the core only.
- [ ] Owned files: crates/lw-core/src/verdict/**, crates/lw-support-report/src/**, src/web/ui/src/**, src/web/ui/dist/**, CHANGELOG.md, tasks/0295-*.md

## How to check

`TARGET_VOLUME=lw-target-0295 sh scripts/verify-changed.sh`, then full CI.
