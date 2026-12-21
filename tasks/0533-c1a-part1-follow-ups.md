---
id: 0533
title: C1a part 1 follow-ups (review 0516 r1 f1-f5, 0403 r1 f2 rest)
status: dropped
priority: p3
size: s
depends:
branch:
---

## Why

Review 0516 r1 (reviews/2026-12-13-0516-claude-opus-5-5.md) found no must, but five shoulds and
nits. The 0403 r1 f2 rest needed files outside the 0516a1 owned list.

## Done when

- [ ] f1: one helper for "report number before summary.json" (`crates/lw-web/src/api/site.rs` and `sessions.rs` call it).
- [ ] f2: the "listed n of N" note has one condition (`incident_rows.rs` and `i18n/ask.rs`); an ask with only line incidents (8, 5 listed) gets the note. A test fails on master.
- [ ] f3: the UK ask text is natural Ukrainian and says the same as EN (a selection of the newest, not an order).
- [ ] f4: one `limits::is_degraded_signal`, used by `verdict/dbm.rs` and `pack_rules/point.rs`.
- [ ] f5: the web comparison prints -67.4 dBm as "-67.4" through the same rule as the pack (`src/web/ui/src/sessions.ts`).
- [ ] 0403 r1 f2 rest: the `coverage_limits` report field (`analyze/export.rs`, `report.ts`) and the web switch `cmp.not_ranked` -> `m.cp_not_ranked` (`sessions.ts`).
- [ ] No golden change, or each entry explained.

## How to check

Full CI on the CI host; UI build step of AGENTS.md if a UI file changes.

## Dropped

Merged into 0516 (owner yes, 2026-12-21).
