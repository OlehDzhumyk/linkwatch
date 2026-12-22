---
id: 0366
title: "Local checks: no stale binaries in one worktree; ci.sh --docker target per worktree"
status: done
priority: p2
size: s
depends: 0360
branch: t3/task-0366-on-base
---

## Why

Wave 4 Opus review of 0360 and the coordinator's local checks (2026-12-07). 0360 gives each
worktree its own target directory in `lw-target-local`. Three gaps stay:

1. Inside one worktree the build still trusts file times. In the 0351 check the first run gave
   891 tests without the new test; it gave 892 only after `touch` on the sources.
2. `scripts/ci.sh --docker` shares one target directory in the volume, the same defect 0360 fixed.
3. `scripts/verify-changed.test.sh` has no case for `VERIFY_CHANGED_TREE`.

Owner rule (ak first): if `ak` has a command for this check, use it and delete the script part.

## Done when

- [x] A changed source in the same worktree always rebuilds (a test fails when a stale binary runs).
- [x] `ci.sh --docker` uses a per-worktree target, or the script is replaced by an `ak` command.
- [x] `verify-changed.test.sh` covers `VERIFY_CHANGED_TREE`.
- [x] `scripts/verify-changed.sh` header states one checkout per target volume: its cleanup deletes `wt/*`
      folders that this checkout's worktree list does not show (arch review 9 f5, 2026-12-07).
      Evidence (2026-12-13): not done (the header, scripts/verify-changed.sh:17, states the cleanup but not the rule): moved to task 0516 (C1).
- [x] AGENTS.md and HANDOFF trap lines match the result (lead after merge; coordinator.md template line too).

## How to check

`sh scripts/verify-changed.test.sh`; `ak ci remote`.

## Results (2026-12-07)

- Fix: `stamp_sources` in `scripts/verify-changed.sh` gives each file in the container copy the time
  of the run that first saw its content. Not chosen: a touch of every file (it builds the whole
  workspace on each run) and Cargo `-Zchecksum-freshness` (nightly only).
- Red on the base: `a changed source with an old file time is built again` printed `tests: ok`.
- Local Docker, `lw-speed` and 4 dependents: first run 124 s; no change 9 s, 0 `Compiling` or
  `Checking` lines; a failing test with a file time of 2020 failed the run (33 s).
- `ak` first: no `ak` command does this check. `ak ci remote` takes only committed files and no
  `testdata/golden/local-*`, so the script stays.
- `ci.sh --docker`: the change is in `.git/handover/0366-ci.patch` (owner-only file). With the patch
  applied, the full run passed with `OFFLINE=1` (4 hygiene gates skipped).

## Open

- Box 2: the owner applies the patch.
- Box 4: AGENTS.md is done. The coordinator changes the HANDOFF trap line and the 0360 sentence of
  the brief template in `docs/process/coordinator.md`.

## Not covered

- If the clock of the container host goes back between two runs, a changed file can look old.
