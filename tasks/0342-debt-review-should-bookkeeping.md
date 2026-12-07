---
id: 0342
title: "Debt wave: every open review should and Follow-up has a task id, a fix or a reason"
status: done
priority: p1
size: s
depends:
branch: t3/task-0342-on-base
---

## Why

Owner 2026-12-07: a debt wave after wave 3. `ak status` lists about 20 shoulds of merged review
rounds without a `-> NNNN` task id; 11 done task files keep open `## Follow-ups` lines.

## Done when

- [x] Each should of a merged round that `ak status` lists has `-> NNNN` (an existing or a new task
      file), or `-> none: <reason>` if the project format allows it (check `ak review` help).
- [x] Each `## Follow-ups` line of a done task file is closed (already fixed: name the commit),
      moved to a task file, or dropped with a reason. Same work is grouped into one new task.
- [x] New task files are small and follow `tasks/README.md`; no code change in this branch.
- [x] `ak status` shows no merged-round should without a task id.

## Decisions

- `ak` reads `-> NNNN` only right after the place field (`fN: level VERDICT state place -> NNNN
  title`); a trailing arrow is plain text. `-> none:` is not a format: a dropped line is `closed`
  with "(dropped, task 0342: reason)". A fixed line is `closed` with "(fixed <hash>: ...)"; every
  hash is on master.
- New tasks 0346-0353. Architecture review 6 f7 (advisor busy 60 %, bufferbloat 80 ms) is a line
  in 0346: named constants, values unchanged (frozen extension).

## How to check

`ak status` lists no merged-round should without a task id; `ak privacy` ok.

## How to check

`ak status` lists no merged-round should without a task id; `ak privacy` ok.

## How to check

`ak status` lists no merged-round should without a task id; `ak privacy` ok.

## Follow-ups
