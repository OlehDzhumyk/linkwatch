---
id: 0451
title: 1.0 spec pack: ADR 0018 evidence bundle, evidence levels, canary mark and stats keys, CompareReport.blinds removal
status: done
priority: p1
size: m
depends:
branch: t3/w46-0451
---

## Why

Plan 1.0 (coordinator, 2026-12-09) decision D4: one owner questionnaire covers the formats and
keys of 0427, 0431, 0428, 0429 and the 0403 API field removal, so waves W4-W7 run with no
further waits. Design: docs/design/EVIDENCE-AND-CANARY.md. Docs only, no code.

## Done when

- [x] docs/adr/0018-evidence-bundle.md (status: proposed): bundle layout and format version, what it holds (kernel and journal template hits, raw sample window, no packets), size budget, redaction, `linkwatch evidence` CLI, readers (UI, CLI, pack), retention link to ADR 0013 D-rules (0326 2d).
- [x] docs/design/evidence-levels.md: `[evidence] level` = basic / diagnose / deep, `linkwatch level`, the unit drop-in (journal group only at diagnose, owner option a), what each level collects, the check line.
- [x] docs/design/canary-mark-and-stats.md: `linkwatch mark` and the mark API (0428), the canary statistics view per day, week, month and the digest key (off by default, opt-in push at most) (0429), the 0403 removal of `CompareReport.blinds`.
- [x] Each doc ends with "Owner questions": max 4 each, each with options and a recommended option.
- [x] No new Verdict, cause or Attribution (analyzer frozen). Every new recorded field is optional and additive.

## How to check

`ak check fast` (docs gates). Owner questionnaire on the three docs.

## Result

ADR 0018 (proposed), docs/design/evidence-levels.md and docs/design/canary-mark-and-stats.md.
Each ends with owner questions (4 each, one recommended option each). ADR 0017 does not exist
at the base; the docs cite ADR 0013 for retention.
Review r2 findings: tasks/done/0452-spec-pack-r2-fixes.md.
