---
id: 0626
title: "Platform signals 1: the model knows which signals a platform gives"
status: done
priority: p3
size: s
depends: 0405
branch: t3/task-0626
---

## Why

Task 0405: a Mac or Windows host gives fewer signals than Linux. A missing signal must read as "unknown", never as "good".
The owner accepted the spec `docs/design/platform-signals.md` on 2026-12-22 (option a for D1 to D5). This is item 1 of its section 8.

## Done when

- [x] Item 1 of section 8 is built as the spec says; the item names its files.
- [x] Each row of the column "The row that fails without it" is a test, red without the change.
- [x] A Linux session gives the same result as before.
- [x] No golden file changes.

## How to check

The tests of item 1; full CI.
