---
id: 0271
title: UX4: small findings of the UI critic (UK units, point names, phone text, token page, map colours, switch point)
status: dropped
priority: p3
size: m
depends:
branch:
---

## Why

UI/UX critic, task 0267 (2026-12-06, synthetic demo only).
1. UK mixes `ms` and English words, decimal point, two terms for session, doubled tooltip prefix.
2. Raw point id where a name is expected.
3. Phone says "Point at the timeline"; axes without units.
4. The no-token page is a bare English string.
5. Map status colours look like quality.
6. "Switch point" preselects the current point.
7. The header pill repeats the headline.

## Done when

- [ ] Each item is fixed, or the task says why it stays.
- [ ] Owned files: src/web/ui/**, crates/lw-web/src/**, CHANGELOG.md

## How to check

Synthetic data only (demo or a test). Full CI passes.

## Dropped

Merged into 0537 (triage 0595, 2026-12-22). State of the 7 items on b841f044:
1. Open: `format.ts:69` and `timeline_draw.ts:89` write "ms"; `toFixed` gives a decimal point; `locale_uk.ts` has both "сеанс" and "сесія"; `tip.verdict.norm` repeats the prefix "Норма:".
2. Open: `system.ts:93` shows the raw point id.
3. Open: `live.tl_hint` and `wifi.spec_hint` say "Point at". The signal axis has no unit (`timeline_draw.ts:95-96`).
4. Done: the sign-in page is English and Ukrainian (`crates/lw-web/src/signin.rs:103-154`).
5. Open: `st-done` and `res-ok` share the green colour (`style.css:649,669`).
6. Open: `measure.ts:50` preselects the current point.
7. Open: the header pill (`cards.ts:22`) and the hero show the same headline.
