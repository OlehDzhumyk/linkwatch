---
id: 0629
title: "Platform signals 4: a missing signal lowers the certainty of the analyzer"
status: todo
priority: p3
size: l
depends: 0628
branch:
---

## Why

Task 0405: a Mac or Windows host gives fewer signals than Linux. A missing signal must read as "unknown", never as "good".
The owner accepted the spec `docs/design/platform-signals.md` on 2026-12-22 (option a for D1 to D5). This is item 4 of its section 8.

## Done when

- [ ] Item 4 of section 8 is built as the spec says; the item names its files.
- [ ] Each row of the column "The row that fails without it" is a test, red without the change.
- [ ] A Linux session gives the same result as before.
- [ ] No golden file changes; the check with the private sessions passes.

## How to check

The tests of item 4; full CI.
