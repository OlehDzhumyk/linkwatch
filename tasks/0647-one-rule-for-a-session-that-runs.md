---
id: 0647
title: "One cheap rule for a session that runs: `level`, `check`, `sessions` and the start"
status: todo
priority: p2
size: m
depends: 0638
branch:
---

## Why

Task 0638 gave one rule for "the newest run stopped" (`lw_store::newest_run_stopped`). Its review found what is left:

1. `linkwatch sessions` (`src/cli/reports.rs`) prints `done` for a continued session that records now.
2. `unfinished` (`session_choice.rs`): a continued run that crashed counts as closed, so a start continues it only within 12 h.
3. The rule reads all event files of a long session, also each `.gz`. The start check of the service does this too and then does not use the result: load on the measuring host.
4. After a clock step of more than one day, `last_level_event` takes the level of the older run, because it uses the order of the files and not `seq`. `level_task/cache.rs` does the same.
5. A full disk can lose the `stop` event: `level` then says "in force" for at most 60 s after a clean stop.

## Done when

- [ ] `linkwatch sessions` does not print `done` for a continued session that records now.
- [ ] A table says what a start does after a clean stop, a crash of the first run and a crash of a continued run, before and after 12 h. The rule changes only for the crash of a continued run.
- [ ] The start check reads no event file. `level` and `check` read a bounded number of files.
- [ ] The level event with the highest `seq` decides.
- [ ] `summary.json` has the id of its run (optional field); an older file without it uses the `stop` event.
- [ ] Tests also with a `.gz` day, a torn last line and a line of a newer version. No golden file changes.

## How to check

The tests; the checks of AGENTS.md "Verifying".
