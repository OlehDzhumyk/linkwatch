---
id: 0631
title: "Platform signals 6: canary, alerts, pack and guest view show missing signals"
status: todo
priority: p3
size: m
depends: 0629, 0632
branch:
---

## Why

Task 0405: a Mac or Windows host gives fewer signals than Linux. A missing signal must read as "unknown", never as "good".
The owner accepted the spec `docs/design/platform-signals.md` on 2026-12-22 (option a for D1 to D5). This is item 6 of its section 8.

## Done when

- [ ] Item 6 of section 8 is built as the spec says; the item names its files.
- [ ] Each row of the column "The row that fails without it" is a test, red without the change.
- [ ] A Linux session gives the same result as before.
- [ ] A Mac in a healthy week gets "linkwatch works. Some checks are not possible on this computer." and not "Canary health unknown." The stored value stays `unknown` (S13 of [docs/design/feature-interaction.md](../docs/design/feature-interaction.md)).
- [ ] The event `signals` has a text in `locale_en.ts` and `locale_uk.ts` (review 0626 f1).
- [ ] No golden file changes.

## How to check

The tests of item 6; the checks of AGENTS.md "Verifying".
