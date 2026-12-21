---
id: 0538
title: Web UI follow-ups from the 1.1.0 second-family review (neon U)
status: dropped
priority: p3
size: s
depends:
branch:
---

## Why

Neon review U of v1.0.0..v1.1.0 (2026-12-19, gemini-4-neon): approve, 0 must, 6 should, all CONFIRMED.
Passed: CSP sinks, API bindings of all new fields, guest hiding, contrast, EN/UK key parity.

## Done when

- [ ] f1: `refreshStats` in `src/web/ui/src/stats.ts:125` redraws the failed state (error text and Retry) in the new language.
- [ ] f2: the outages table of the Statistics panel sits in `div.scroll` (`stats.ts:70`); no horizontal page scroll at phone width.
- [ ] f3: a language switch after a failed `/api/report` keeps the error banner and Retry (`report.ts:417`), not "Analysing...".
- [ ] f4: the evidence detail shows words, not the raw `template`, `attribution`, `confidence` codes; `refreshEvidence` redraws its failed and empty states (`evidence.ts:64`).
- [ ] f5: all 13 `HostAlertKind` values have EN and UK words (`format.ts:347`); with the 0537 item for `manager` and `public_addr`.
- [ ] f6 (owner decides, language): `троттлінг` in 7 keys and `за замовчуванням` (`locale_uk.ts:706-707`); a natural Ukrainian word.

## How to check

`npm ci --ignore-scripts && npm run check && npm run build` from the repo root; commit `dist`. Full CI on the CI host.

## Dropped

Merged into 0537 (owner yes, 2026-12-21).
