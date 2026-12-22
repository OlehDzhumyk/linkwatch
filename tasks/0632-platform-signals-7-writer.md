---
id: 0632
title: "Platform signals 7: the recorder writes the signal set (format 2)"
status: todo
priority: p3
size: m
depends: 0626, 0627, 0628, 0629, 0630, 0631, 0703
branch:
---

## Why

Task 0405: a Mac or Windows host gives fewer signals than Linux. A missing signal must read as "unknown", never as "good".
The owner accepted the spec `docs/design/platform-signals.md` on 2026-12-22 (option a for D1 to D5). This is item 7 of its section 8.

## Done when

- [ ] Item 7 of section 8 is built as the spec says; the item names its files.
- [ ] Each row of the column "The row that fails without it" is a test, red without the change.
- [ ] Scenarios S9 and S12 of [docs/design/feature-interaction.md](../docs/design/feature-interaction.md) are green with a real written set: Linux and Mac, and an old session.
- [ ] A Linux session gives the same result as before.
- [ ] No golden file changes.

## How to check

The tests of item 7; full CI.
