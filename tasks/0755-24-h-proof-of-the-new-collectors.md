---
id: 0755
title: "One recording of 7 days proves the new collectors"
status: blocked
priority: p2
size: s
depends: 0667, 0670, 0671, 0672, 0674
branch:
---

## Why

Replaces the last boxes of tasks 0230 and 0231 (owner 2026-12-23). One recording for all collectors, not one for each task.
The owner accepted one recording of 7 days on the lab host after the last Linux collector (2026-12-23). It also serves 0672 and 0644. Blocked until then; the owner names the day. It is a CI host now (HANDOFF section 2).

## Done when

- [ ] One real session of 7 days on the lab host has each new event of 0667, 0670, 0671, 0672 and 0674, or its `reader_state`. Collectors that are merged by then are in the list too.
- [ ] The report gives counts, bytes per day and the time of each read. It has no raw line and no address.
- [ ] A follow-up task names the first reader of the data: the scenarios in `tasks/0230-*.md` and `tasks/0231-*.md` (section 3 of each).
- [ ] The HTTP probe (0675) is off by default, so this proof does not need it.
- [ ] One table adds up all collectors together: CPU time and MB per day.
- [ ] The table names the first reader of each new event. An event with no reader after the analysis is a candidate to remove.

## How to check

The report; `linkwatch analyze` on the session gives no new blame.

Files you own: `tasks/0755-*.md`, the follow-up task file
