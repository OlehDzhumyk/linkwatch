---
id: 0366
title: "Local checks: no stale binaries in one worktree; ci.sh --docker target per worktree"
status: todo
priority: p2
size: s
depends: 0360
branch:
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

- [ ] A changed source in the same worktree always rebuilds (a test fails when a stale binary runs).
- [ ] `ci.sh --docker` uses a per-worktree target, or the script is replaced by an `ak` command.
- [ ] `verify-changed.test.sh` covers `VERIFY_CHANGED_TREE`.
- [ ] AGENTS.md and HANDOFF trap lines match the result.

## How to check

`sh scripts/verify-changed.test.sh`; `ak ci remote`.
