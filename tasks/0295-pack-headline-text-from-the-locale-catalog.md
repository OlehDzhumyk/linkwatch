---
id: 0295
title: Support pack: delete duplicated headline and session-row rules
status: done
priority: p2
size: s
depends: 0300
branch: t3/task-0295
---

## Why

Opus review 7 (2026-12-06, range 640fa34..551be19), deletion item S1. `lw-support-report/src/i18n/headline.rs` copies every UK `vc.*` sentence; `catalog.rs` `uk()` + `fill()` give the same text. Also S6: the core omits the `inconclusive` argument when the count is 0, so `headline.rs` and `report.ts` drop their copies of that rule. Model: Sonnet.

## Done when

- [x] The match arms and their mirror test are deleted; pack text is unchanged.
- [x] The inconclusive-count rule is in the core only.
- [x] Owned files: crates/lw-core/src/verdict/**, crates/lw-support-report/src/**, src/web/ui/src/**, src/web/ui/dist/**, CHANGELOG.md, tasks/0295-*.md
- [x] (from 0254, merged here) `crates/lw-support-report/src/pack_types.rs:115` and the generated `src/web/ui/src/api/SupportPack.ts:15` still say "an ISP hop that was never found": use words that match ADR 0009 (an unseen ISP hop is not the line).
- [x] (from 0254) `crates/lw-support-report/src/redact/paths.rs`: the `"bearer"` literal is written at lines 19, 134 and 310: one list.

- [x] The open items of task 0296 (one SessionRow builder, one primary-path rule).

## How to check

`TARGET_VOLUME=lw-target-0295 sh scripts/verify-changed.sh`, then full CI.
