---
id: 0275
title: Coordinator: shared coordinate skill, session safe to close after a wave
status: dropped
priority: p2
size: s
depends:
branch:
---

## Why

Owner yes, 2026-12-06 (exception to the freeze). After each wave the session must be safe to close; more waves only when the owner asks.

## Done when

- [ ] The `coordinate` skill from the agent-workflows template is in the project; a script checks HANDOFF.md.
- [ ] Rule 9 of docs/process/coordinator.md is merged with it; no rule is in two places.

## How to check

Run the check on a stale HANDOFF.md (fails) and on a current one (passes).

## Dropped

global coordinate skill is the canon text (HANDOFF §5); no project SKILL.md (coordinator decision 2026-12-13, owner may revert)
