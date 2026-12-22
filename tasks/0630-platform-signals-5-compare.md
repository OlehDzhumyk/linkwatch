---
id: 0630
title: "Platform signals 5: compare does not trust a point with missing signals"
status: todo
priority: p3
size: m
depends: 0628, 0622, 0648
branch:
---

## Why

Task 0405: a Mac or Windows host gives fewer signals than Linux. A missing signal must read as "unknown", never as "good".
The owner accepted the spec `docs/design/platform-signals.md` on 2026-12-22 (option a for D1 to D5). This is item 5 of its section 8.
Depends on 0648: a placeholder router MAC makes two homes "the same network". [docs/design/feature-interaction.md](../docs/design/feature-interaction.md) (S9, X9) adds one rule for
each `inconclusive` incident, also on Linux (busy channel, weak signal). It waits for the owner's yes on D4 of that document.

## Done when

- [ ] Item 5 of section 8 is built as the spec says; the item names its files.
- [ ] Each row of the column "The row that fails without it" is a test, red without the change.
- [ ] Two Linux sessions give the same result as before, except the next line.
- [ ] After the yes on D4: two devices with inconclusive incidents in the same time give `not_confirmed` with the text "this was not a fault of one device". No layer is named. A separate commit.
- [ ] No golden file changes, or each entry is explained; the check with the private sessions passes.

## How to check

The tests of item 5; full CI.
