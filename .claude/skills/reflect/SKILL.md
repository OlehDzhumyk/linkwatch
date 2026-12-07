---
name: reflect
description: End-of-wave lessons. Find owner corrections, repeated round-1 musts and retries in this session, route each to a check, a known trap or a fix in an existing skill, and apply only the rows that the owner approves. The coordinator follows this file before it rewrites HANDOFF.md (coordinator.md rule 9).
disable-model-invocation: true
---

# /reflect

You are the coordinator, at the end of a wave. You turn this session's mistakes into structure, so the next session does not repeat them.

## 1. Find
Look only at this session and the files of this wave:
- **Owner corrections:** each message where the owner said "no", "not this", "again" or changed your plan or output.
- **Repeated round-1 musts:** a `must` of the same kind on 2 or more branches, or a kind that `reviews/` or "Known traps" already has.
- **Retries:** a worker sent back, a check red 2 or more times, a task relaunched, a tool call that failed for the same reason more than once.
Skip a one-off that cannot occur again. Skip a lesson that a check, a trap or a skill already holds (name where).

## 2. Route (first match wins)
1. **Check.** The mistake can be caught by a test, lint rule, hook, script, `ak check` gate or `ak merge` rule: write a task file "encode check" (`ak tasks`). It names the check and the past commit or input on which it must fail.
2. **Known trap.** No check is possible, and the mistake costs a retry: one line in `HANDOFF.md` "Known traps" (trap, symptom, what to do).
3. **Fix in an existing skill or template.** The mistake comes from a step that a skill or template gives wrong or does not give: a short edit of that file, with an example of the failure.
Never create a new rule, skill or process file. A task file for a check is the only new file.
Prose comes last because the same mistake returned after a sentence and did not return after a script (coordinator.md rule 14: a must that comes back becomes a test or gate).

## 3. Show
Show the owner one table, then stop and wait:
```text
| # | what happened (evidence: message, branch, review file) | count | route | exact change (file and text, or task title) |
```
Recommend a row for each route. A row with count 1 and no high impact: recommend "skip".

## 4. Apply
1. Apply only the rows that the owner approves. A skill or template change is a task: a worker branch, a review, `ak merge` (owner-only `.claude/` files: a patch in `.git/handover/`). Task files and `HANDOFF.md` change directly.
2. Unattended (no owner in the chat): do not apply. Write the table in `HANDOFF.md` "Needs owner".
3. A change to a skill affects every later agent. Never apply it without approval.

## Report
`REFLECT: <n> found, <n> approved -> checks <n>, traps <n>, skill fixes <n>; skipped <n>`
