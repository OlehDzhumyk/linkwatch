---
id: 0125
title: R1: final Opus architecture review
status: todo
priority: p1
size: m
depends: 0123, 0124
branch: 
---

## Why

Every documented rule must be enforced by CI, not by review. This review finds the rules that are not.

## Done when

- [ ] `architecture-reviewer` runs on the whole range since the last review.
- [ ] Each rule in AGENTS.md and CONTRACTS.md is enforced by CI or has a task.
- [ ] Must-fix findings are fixed or have tasks.

## How to check

Read the reviewer report; compare each documented rule with a CI step.
