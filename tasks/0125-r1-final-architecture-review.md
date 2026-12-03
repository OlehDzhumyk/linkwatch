---
id: 0125
title: R1: final Opus architecture review
status: done
priority: p1
size: m
depends: 0123, 0124
branch: 
---

## Why

DONE 2026-12-03: R1 and R1b reviewed the 0213 branch (behaviour 9/10, architecture 7/10, then 4 must-fix items fixed); merged as 63fb442. The remaining rule (layer test) is task 0215.

Every documented rule must be enforced by CI, not by review. This review finds the rules that are not.

## Done when

- [x] `architecture-reviewer` runs on the whole range since the last review.
- [x] Each rule in AGENTS.md and CONTRACTS.md is enforced by CI or has a task.
- [x] Must-fix findings are fixed or have tasks.

## How to check

Read the reviewer report; compare each documented rule with a CI step.
