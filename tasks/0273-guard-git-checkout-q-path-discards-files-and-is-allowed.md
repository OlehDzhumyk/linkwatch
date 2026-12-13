---
id: 0273
title: Guard: git checkout -q <path> discards files and is allowed
status: dropped
priority: p2
size: xs
depends:
branch:
---

## Why

Worker of task 0272, 2026-12-06: the guard blocks `git checkout -- <paths>` but allows `git checkout -q <path>`.

## Done when

- [ ] The guard table test has rows for `git checkout -q <path>` and `git checkout <path>`; both are blocked.
- [ ] A branch switch (`git checkout <branch>`, `git switch`) stays allowed.

## How to check

`sh .claude/hooks/guard.test.sh`

## Dropped

guard.sh is gone (41181341). Owner rule 2026-12-06: no own command parser; use settings permissions.
