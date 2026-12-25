---
id: 0276
title: UI: screen card for the Now view and a screenshot script
status: dropped
priority: p3
size: m
depends:
branch:
---

## Why

Owner yes, 2026-12-06. Start after task 0265. A UI worker needs a written target to compare with.

## Done when

- [ ] A card for the Now view: how it must feel and must not, relation to other views, what must not happen (format: agent-workflows topics/ux-logic.md).
- [ ] A feel or a reason that is not known is written as "unknown: owner" and the owner is asked.
- [x] The owner decided the open mismatches NOW-E05 and NOW-E08. Owner, 2026-12-22: the speed panel stays where it is (NOW-E05). The hero shows one main advice when there is a problem (NOW-E08).
- [ ] The hero shows that one advice; the owner sees a picture before the merge.
- [ ] One command makes the screenshot of the view from demo data.
  - Prerequisite done: `node scripts/ui-demo.mjs` serves demo data (`docs/ui-demo.md`). The
    screenshot command is not written yet.

## How to check

The owner reads the card; the command gives the screenshot.

## Dropped

2026-12-25: the screen files docs/ui (0855) replace the card; the picture and the advice of the hero are in 0814
