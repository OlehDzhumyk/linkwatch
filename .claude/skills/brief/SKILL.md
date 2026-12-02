---
name: brief
description: Write a delegate brief for one or more linkwatch task files (tasks/NNNN-*.md) from the coordinator template, with owned files, the agent's CI volume and the report format. Use before delegate_task.
argument-hint: <task id> [<task id> ...]
---

Write the brief for task(s) `$ARGUMENTS`.

1. Read each `tasks/<id>-*.md` and the template in docs/process/coordinator.md ("Brief template").
2. Read `HANDOFF.md` ("Running now") to learn which files other agents own now.
3. Find the files each item touches (grep). List them as "Files you own". If one is owned by a
   running agent, say so and stop: the tasks cannot run in parallel.
4. Fill the template exactly. Add these lines every time:
   - Plan depth: a task that changes a database or report format, config, a CLI flag or the
     golden output format needs a spec with the owner's yes first: do not write the brief, say so.
   - `Kind:` refactor (no golden change) or behaviour change (golden diff explained per entry,
     `Golden-change:` trailer).
   - `Setup: cp -R <main checkout>/testdata/golden/local-* testdata/golden/`, with the main
     checkout path from the first line of `git worktree list`.
   - `Verify: TARGET_VOLUME=lw-target-<id> scripts/ci.sh --docker` (the first id if several).
   - `Base:` the commit of `master` now (`git rev-parse --short master`), with the template's check line.
   - "Files you own" with each path or glob in backticks.
   - `Set status: done in each task file on your branch. Commit; do not push or merge.`
   - The `Stop when:`, `WIP:` and `Resume:` lines of the template, unchanged.
   - `Rejects:` one pass/fail check that FAILS on the most plausible wrong implementation (a
     test row, a command with its wrong output). Write one for every behaviour-change task. If
     you cannot name one, ask the owner; do not invent a weak one. For a refactor write
     "no golden file changes".
   - Report: commits, test count, CI result, the output of the Rejects check, golden diff
     explanation, surfaces hit (AGENTS.md "Hit every surface"), what is left.
5. Keep it short: the agent reads AGENTS.md itself. Do not copy the task text; name the file.
6. Save the brief to `$(git rev-parse --git-common-dir)/briefs/<id>.md` (outside the tree;
   `merge.sh --owns` reads it). Print the brief. Do not start the agent unless the user asked for it.
