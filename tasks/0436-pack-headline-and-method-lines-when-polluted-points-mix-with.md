---
id: 0436
title: Pack headline and method lines when polluted points mix with a clean point; demo screenshot time format
status: blocked
priority: p3
size: s
depends:
branch: t3/w51-0436
---

## Why

Follow-ups from reviews/2026-12-08-0414-claude-opus-5-5-r1.md and 0418 r1 (2026-12-08). Kind: behaviour change (pack words). Model: Sonnet.

1. (0414 f1) Polluted B measured, clean C has no data: the pack says "No path was measured"; false for the pack. Want: "Only busy or faulty points measured; the other points measured nothing." (no layer, no blame).
2. (0414 f5) `other_network` and `dhcp_server_changed` come before `all_points_polluted` (verdict/evidence.rs:70). Owner decision 2026-12-08: keep the order and add "and every point was busy" (EN and natural UK) to the earlier sentence.
3. (0414 f6) Method lines say "wired Ethernet monitoring" when only polluted points had a cable: add "(on a busy or faulty point)".
4. (0414 f2, f3, f4) Use `counted_sessions` in pack_rules/wifi_only.rs:61,76,89; rename PackFacts `counted_wired` to `counted_wired_paths`; add the test row "all polluted, with cables".
5. (0418 f4) README screenshot: 12-hour and 24-hour times mixed; Measuring card "6.0 h of 2.0 h" (scripts/ui-demo/data). Fix the demo data or UI, then a new screenshot.

## Blocked (2026-12-09)

Done on the branch: items 3 and 4; item 5 for the "6.0 h of 2.0 h" demo data only. Open: items 1,
2 and the time format of item 5 (with the new screenshot). They need files outside the brief:

- Items 1 and 2: `crates/lw-core/src/verdict/text.rs` (the Ukrainian headline words, task 0420).
- Item 1 (a new headline code): `crates/lw-core/src/verdict/mod.rs`, `verdict/all_polluted.rs`,
  `verdict/tests.rs`, `src/web/ui/src/locale_en.ts`, `locale_uk.ts`, `src/web/ui/dist`.
- Item 5: `src/web/ui/src/format.ts` and `dist`. English gets 12-hour text there and 24-hour chart
  labels in `chart_draw.ts`; demo data cannot change this.

## Done when

- [ ] Each item has a row red on base (item 5: a new synthetic screenshot); golden diff none.
- [ ] EN and natural UK; CHANGELOG.

## How to check

Full CI; local golden check.
