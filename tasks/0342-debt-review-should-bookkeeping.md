---
id: 0342
title: "Debt wave: every open review should and Follow-up has a task id, a fix or a reason"
status: doing
priority: p1
size: s
depends:
branch: t3/task-0342-on-base
---

## Why

Owner 2026-12-07: a debt wave after wave 3. `ak status` lists about 20 shoulds of merged review
rounds without a `-> NNNN` task id; 11 done task files keep open `## Follow-ups` lines.

## Done when

- [ ] Each should of a merged round that `ak status` lists has `-> NNNN` (an existing or a new task
      file), or `-> none: <reason>` if the project format allows it (check `ak review` help).
- [ ] Each `## Follow-ups` line of a done task file is closed (already fixed: name the commit),
      moved to a task file, or dropped with a reason. Same work is grouped into one new task.
- [ ] New task files are small and follow `tasks/README.md`; no code change in this branch.
- [ ] `ak status` shows no merged-round should without a task id.

## How to check

`ak status` lists no merged-round should without a task id; `ak privacy` ok.

## Follow-ups
