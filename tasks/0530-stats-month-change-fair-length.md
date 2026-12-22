---
id: 0530
title: "Statistics: compare Month outage counts over periods of the same length"
status: done
priority: p3
size: s
depends: 0522
branch: t3/task-0530
---

## Why

Review 0522 r3 f2 (old since task 0429): for Month, the period change compares outage counts of
the month so far with the whole previous month (with today = the 11th and 1 outage per day it
shows "28 -> 10"; on the 1st, January against February). Availability is a ratio and is fair;
the count is not. Week and Day are fair since 0522. Also r3 f3 (owner decision): on the 1st, a
day without a summary at the end of the last month is not shown.

## Done when

- Moved to 0599: The Month change compares counts over the same number of days (or per-day rates); the UI text says which.
- Moved to 0599: A test row (1 outage per day, today = the 11th) shows no change; it fails on the code of 0522.
- [x] A decision line for r3 f3. Owner, 2026-12-22: keep it. On the 1st, the last day of the month before is not shown until its summary exists; `docs/LIMITS.md` says so.

## How to check

`cargo test -p lw-session` on the CI host.
