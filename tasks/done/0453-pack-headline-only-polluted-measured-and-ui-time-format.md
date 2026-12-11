---
id: 0453
title: Pack headline code when only polluted points measured; one time format in the UI and the demo screenshot (0436 items 1 and 5)
status: done
priority: p2
size: s
depends: 0436, 0443
branch:
---

## Why

Split from 0436 (2026-12-09): items 1 and 5 need the UI files (locales, `format.ts`, `dist`),
which belong to the UI chain (0443 step 3 now). Kind: behaviour change (headline text code,
not a Verdict). Model: Sonnet. Starts after 0443 step 3 merges.

1. (0414 f1) Polluted B measured, clean C has no data: the pack says "No path was measured";
   false. Want a headline text code: "Only busy or faulty points measured; the other points
   measured nothing." (no layer, no blame). Files: `crates/lw-core/src/verdict/{mod.rs,text.rs,
   all_polluted.rs,tests.rs}`, `vc.<code>` in `locale_en.ts` and `locale_uk.ts`, `dist`.
2. (0418 f4) One time format: English UI text is 12-hour (`format.ts`), chart labels 24-hour
   (`chart_draw.ts`). Coordinator default (owner question D9): 24-hour in the English UI too.
   Then fix the demo data ("6.0 h of 2.0 h") and make a new README screenshot.

## Done when

- [x] Item 1: a test row red on base; EN and natural UK; check-ui passes.
- [x] Item 2: one time format on every UI surface; demo data fixed; new synthetic screenshot.
- [x] Golden diff none; CHANGELOG.
- [x] Review 0436 f2: move the demo-data sentence (CHANGELOG, method-line entry) to its own entry.
- [x] Review 0436 f3: `methodology_lines` (crates/lw-support-report/src/i18n.rs) takes 4 bools; use a small struct.

## How to check

Full CI; local golden check; `npm run check && npm run build`.
