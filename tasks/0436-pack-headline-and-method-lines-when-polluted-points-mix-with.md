---
id: 0436
title: Pack headline and method lines when polluted points mix with a clean point; demo screenshot time format
status: done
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

## Result (2026-12-09)

Items 1 and 5 moved to 0453. Items 2, 3 and 4 are done here. The demo plan data of item 5 is done
too (no point has more measured time than its target); the time format and the screenshot are not.

## Done when

- [x] Item 2: a row red on base; EN and natural UK.
- [x] Item 3: a row red on base; EN and natural UK.
- [x] Item 4: `counted_sessions`, the rename and the test row (a refactor: no red row is possible).
- [x] Golden diff none; CHANGELOG.

## How to check

Full CI; local golden check.
