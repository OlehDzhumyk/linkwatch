---
id: 0745
title: "Fault lab 6: the first report"
status: blocked
priority: p2
size: s
depends: 0743, 0744
branch:
---

## Why

This is the purpose of the lab: a measured accuracy of today, before any rule changes.
Specification: [docs/design/fault-lab.md](../docs/design/fault-lab.md), sections 2 and 7, decision 4. No work before the pause ends and before the owner accepts the draft.

## Done when

- [ ] One full set: 20 runs for each row, Q0 for 60 min. The seed list, the commit and the table hash stand in the report.
- [ ] The report `docs/process/fault-lab-report.md` has the table of section 2 for each row, false alarms per healthy hour, time to detect, invalid runs and the naive rule.
- [ ] The first line says: the result is for these faults, not for real homes.
- [ ] No total percentage. Each rate has its 95 % range. A row with less than 20 valid runs says so.
- [ ] The `accept` values are the same as before the run: the table hash in the truth equals the one in git before the first run. A value that was adjusted after the run is red here.
- [ ] Each wrong row has a new task with the evidence, or a reason why the lab is wrong. No rule and no threshold changes here.
- [ ] The report names the rows where the naive rule is equal to linkwatch.

## How to check

A second person runs `score.py` on the artifact and gets the same table.

Files you own: `docs/process/fault-lab-report.md` (new), new files in `tasks/`, `tasks/0745-*.md`
