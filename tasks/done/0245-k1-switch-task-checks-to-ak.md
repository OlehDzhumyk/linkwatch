---
id: 0245
title: K1: switch the task checks to `ak tasks` (agent-kit cc8e37c); delete tools/tasks.py
status: done
priority: p2
size: xs
depends: 
branch: t3/task-0245-ak-tasks
---

## Why

Owner request through the agent-kit coordinator, 2026-12-03 (brief: agent-kit
docs/adoption.md §2 and docs/tasks.md). `ak tasks` is ready. Read-only check on master 022c80b:
`ak tasks check` -> `tasks: ok (147 files)`; `ak tasks next` and `tools/tasks.py next` both print
`0208 p1 L24: ...` with the same path (recorded by the coordinator).

1. Replace `tools/tasks.py check` with `ak tasks check` in `scripts/ci.sh`, `scripts/verify-fast.sh`
   and `.github/workflows/ci.yml`. GitHub CI installs `ak` with
   `cargo install --git <agent-kit URL> --rev cc8e37c ak-cli --locked`,
   cached with the cargo cache of task 0214 (if 0214 is not merged, run the check only in local CI
   and say so). Local CI and verify-fast fail with a clear message when `ak` is missing.
2. Replace `tools/tasks.py list/next` in docs and skills with `ak tasks list/next`
   (`ak tasks next --all`, `ak tasks move <id> <status>`, `ak tasks new`): `tasks/README.md`,
   `docs/process/coordinator.md`, `docs/process/rules-map.md`, `HANDOFF.md` header.
3. Delete `tools/tasks.py` and `tools/test_tasks.py` in the same change.
4. Do not run `ak hooks install`; keep the guard hooks; do not change agent-kit; do not switch merge,
   verify-fast steps other than the task check, doc paths, trailers or metrics.

Anything in `ak tasks` that does not fit linkwatch goes into the report (it becomes an agent-kit task).
Task 2 of the brief (ratchet regex rules) is a later task after this one merges.

Model: Sonnet. Kind: tooling (owner exception to the tooling pause).

## Done when

- [x] Before the delete: `ak tasks next` equals `tools/tasks.py next` (both outputs in the report).
- [x] No `tasks.py` reference left (`grep` shown); full CI passes locally (the merge CI). GitHub CI after the merge: the coordinator checks it with the 0214 runs.

## How to check

`TARGET_VOLUME=lw-target-0245 scripts/ci.sh --docker`; `ak tasks check`.
Files you own: `scripts/ci.sh`, `scripts/verify-fast.sh`, `.github/workflows/ci.yml`, `tools/tasks.py`, `tools/test_tasks.py`, `tasks/README.md`, `docs/process/**`, `.claude/skills/**`, `tasks/done/0245-*.md`.

## Result (coordinator, 2026-12-03)

- Before the delete, on 213ce83: `ak tasks next` and `tools/tasks.py next` both print
  `0208  p1  L24: ...` with the same path. `ak tasks check`: `tasks: ok (148 files)`.
- GitHub CI does not check the task files: agent-kit is a private repository, and the job cannot
  install `ak` without a token. Local CI checks them on the host. Reported to agent-kit.
- `grep tasks.py` finds only this file and three done tasks (history).
