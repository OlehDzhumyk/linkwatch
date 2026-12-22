---
id: 0627
title: "Platform signals 2: lw-sense says \"unreadable\", not \"empty\""
status: doing
priority: p3
size: s
depends: 0626
branch: t3/task-0627
---

## Why

Task 0405: a Mac or Windows host gives fewer signals than Linux. A missing signal must read as "unknown", never as "good".
The owner accepted the spec `docs/design/platform-signals.md` on 2026-12-22 (option a for D1 to D5). This is item 2 of its section 8.

## Done when

- [ ] Item 2 of section 8 is built as the spec says; the item names its files.
- [ ] Each row of the column "The row that fails without it" is a test, red without the change.
- [ ] A Linux session gives the same result as before.
- [ ] No golden file changes.

## How to check

The tests of item 2; full CI.
