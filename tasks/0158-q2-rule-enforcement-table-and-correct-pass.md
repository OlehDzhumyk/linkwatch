---
id: 0158
title: Q2: rule -> enforcement table (rules-map.md) and one correct pass over review findings
status: done
priority: p1
size: m
depends: 0116
branch: t3/rules-map-correct-pass
---

## Why

"Trust pyramid" review (agent-workflows `topics/verification-pyramid.md`, WORKFLOW §6.2 item 8
and §15.2): every rule should say what enforces it, and a class of mistake seen twice must be
encoded at the highest level: architecture or API, then types, then lint or ratchet with a fix
message, then test; prose last. Model: Sonnet (the grouping needs care: the Opus coordinator
reads the class list before tasks are made). Start after W4 (0116) and its review. May run in
parallel with 0157 (other files).

## What

1. **Table in its own file:** `docs/process/rules-map.md` (owner, 2026-12-02: AGENTS.md is
   loaded in every session and is close to its byte budget). Columns `rule | what enforces it`,
   one row per rule of "Ways to hurt yourself" (6 items) and per rule of
   `docs/process/coordinator.md` (rules 1-11). Enforcer is one of: test, gate, ratchet, guard
   hook, CI job, or `judgment`. Name the file or job. A `judgment` row gets one concrete failure
   example (from the repo history, no private data). AGENTS.md gets exactly one line that points
   to the file (cut another line to keep the budget: `tools/agent-context-budget.json` is almost
   full; do not raise it).
2. **One `correct` pass:** read the Opus review reports (range list in `HANDOFF.md`, commits
   `90983be..6e80c0b` and later), the branches that were sent back, and the counts in
   `HANDOFF.md`. Group findings into classes. For each class seen 2 or more times: write the
   evidence (commit or finding), the highest level that can encode it, and one new task file
   (next free id, `todo`, p2) that does it. A class seen once stays in the list as "watch".
3. **HANDOFF "Counts":** add `checks born from review (cumulative): N` with the list of the
   checks (this pass starts the count at the checks that already exist: the size ratchet, the
   scenario tables, the trailer gate, the redaction rows, ...; list each with its origin).

## Done when

- [x] Every rule of both sources has a row; no row has an empty enforcer; each `judgment` row has an example.
- [x] Each named enforcer exists (file, test or job); the check is `ls` or `grep`, shown in the report.
- [x] The class list is in the report: class, count, evidence, level, new task id. No class is
      invented: each has 2 or more cited findings.
- [x] `HANDOFF.md` "Counts" has the new line. `python3 tools/tasks.py check` passes.
- [x] `tools/agent-context-bytes.sh` is at or below the budget.

## How to check

`TARGET_VOLUME=lw-target-0158 scripts/ci.sh --docker` passes. No golden change, no code change.
Files you own: `AGENTS.md` (one line), `docs/process/rules-map.md`, `HANDOFF.md`, new files in
`tasks/`, `tools/agent-context-budget.json` (only with a reason). Do not edit
`docs/process/coordinator.md` (task 0157 owns it); report a wrong rule there instead.
Private data: none in the table, the examples or the evidence (public repository).
