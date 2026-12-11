---
id: 0359
title: "Briefs name the reviewer's invariants and hard cases; the report has SELF-REVIEW"
status: done
priority: p1
size: xs
depends:
branch: t3/task-0359
---

## Why

Request of the agent-workflows coordinator for the owner (2026-12-07). In 19 branches of
2026-12-06/07, 13 had a must in review round 1 and 8 needed round 2. Most musts checked product
rules the brief did not name (router caveat on every surface, no network blame without evidence,
own-activity ticks). The author cannot meet a check it does not see.

## Done when

- [x] docs/process/coordinator.md brief template: goal and Rejects first, `Invariants:`,
      `Hard cases:`, Stop when and Report last, `SELF-REVIEW:` in Report; about 25 lines.
- [x] Rule 14: source of the invariants, the line limit, a must that comes back becomes a test or
      gate, architecture review before a series in one area, the round-1 measure and baseline.
- [x] Owner patch for `.claude/skills/brief/SKILL.md`: `.git/handover/brief-SKILL.md` (the whole new file).

## How to check

Read the template in docs/process/coordinator.md: count its lines (at most about 25 without the
owned-files list); every line has a report field or a gate.

## Follow-ups

- After about 10 branches with the new brief: report round-1 musts and rounds before and after.
