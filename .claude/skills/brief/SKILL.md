---
name: brief
description: Write a delegate brief for one or more linkwatch task files from the coordinator template; use before delegate_task.
argument-hint: <task id> [<task id> ...]
---

Write the brief for task(s) `$ARGUMENTS`.

1. Read each `tasks/<id>-*.md` and the template in docs/process/coordinator.md ("Brief template", rule 14).
2. Read `HANDOFF.md` ("In flight") to learn which files other agents own now.
3. Find the files each item touches (grep). List them as "Files you own". If one is owned by a
   running agent, say so and stop: the tasks cannot run in parallel.
   File finder (2026-12-09, owner): before you write "Files you own", start one `Agent` with
   `subagent_type: "Explore"` and `model: "haiku"` per task (several tasks: one call each, in one
   message). Give it the task file path and the planned change; ask for every file to edit, the
   full struct literals and exhaustive `match` of each changed type (`git grep`), the test mount
   points (`#[path]` lines, `pub(super)` items a test needs), and the compat lists. It returns
   paths with one reason each. Check its list against yours; a path it adds goes in the brief.
   Also list the files that must follow the change (2026-12-09: 0434 and 0423 both stopped on them):
   - a new `EventKind`, record or API type: `crates/lw-store/src/compat_tests.rs`,
     `testdata/compat/session-fields.txt`, `testdata/compat/api-fields.txt`, the ts bindings (append-only);
   - a new or changed text: `src/web/ui/src/locale_en.ts` and `locale_uk.ts`; a changed module rule or limit:
     `docs/CONTRACTS.md`, `docs/LIMITS.md`;
   - a changed CLI flag, value or default: `testdata/compat/cli.txt`; a removed line needs the owner's yes first (0763);
   - a changed field type or struct: every file that names the type (`git grep -l <Type>`), test literals too;
   - a changed existing line in a shared file: say which lines may change (not append-only).
   A file that the work only may need (a test beside the code, a list of types) goes on its own line after
   `Files you own:`: `Adjacent files: <paths>`. `ak merge` then warns and does not stop. The worker
   names each one in its report: `ADJACENT: <path>: <reason>`.
4. Fill the template exactly. Add these lines every time:
   - One behaviour change for each brief. A second one is a second task.
   - Plan depth: a task that changes a database or report format, config, a CLI flag or the
     golden output format needs a spec with the owner's yes first: do not write the brief, say so.
   - `Setup: cp -R <main checkout>/testdata/golden/local-* testdata/golden/`, with the main
     checkout path from the first line of `git worktree list`.
   - `Base:` the commit of `master` now (`git rev-parse --short master`), with the template's check line.
   - `Rejects:` one pass/fail check that fails on the most plausible wrong implementation (a
     test row, a command with its wrong output). Write one for every behaviour-change task. If
     you cannot name one, ask the owner; do not invent a weak one. For a refactor write
     "no golden file changes".
   - `Invariants:` 2-4 yes/no questions, one row for each with an id (`I1: ...`), only product rules this change can
     break. Take them from `.claude/agents/*.md` and the last `reviews/*` files of the touched files.
   - `Hard cases:` the sequences reviewers broke before in this area, one row for each with an id (`H1: ...`). State logic: ask for a
     state table, one row per case, before code.
   - `Red-first:` (bug or behaviour change) first a test that fails on the base; run it and keep
     the red output for the report (field `RED:`). Then fix.
   - `Lever:` (bulk edit, migration, analysis: more than a few obvious edits) do the first unit by
     hand, then a script for all units; diff its result on that unit against the hand version.
     Commit the script under `scripts/` or name its path in the report (field `SCRIPT:`).
   - `Files you own:` backticked paths only, nothing else on that line (`ak merge --brief` reads it).
5. Keep it at about 25 lines, not counting "Files you own". Goal and Rejects first, Stop when and
   Report last. Each line needs a report field or the `ak merge` gate, or it goes. Link files; do
   not copy the task text or AGENTS.md. A new line replaces one.
6. Save the brief to `$(git rev-parse --git-common-dir)/briefs/<id>.md` (outside the tree;
   `ak merge --brief` reads it). Print the brief. Do not start the agent unless the user asked for it.
7. Give the reviewer brief the same Invariants and Hard cases lines, and these two questions:
   - Q9: does the code meet each `Invariants:` question and `Hard cases:` row? Check each
     `SELF-REVIEW:` answer against the code; an answer without evidence counts as no.
   - Q10: bulk change (the same edit in many places, a migration, generated files): is there a
     script in the diff or report, and does the report or the coordinator's check output show
     that a rerun gives the same diff? No script, or no rerun evidence = no.
