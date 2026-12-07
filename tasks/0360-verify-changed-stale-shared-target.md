---
id: 0360
title: "verify-changed can pass on stale binaries when worktrees share lw-target-local"
status: todo
priority: p1
size: s
depends:
branch:
---

## Why

0352 worker report (2026-12-07): all worktrees mount the same volume `lw-target-local` at the
same source path in the container. One run printed `tests: ok` (678 tests) but did not rebuild
`lw-support-report`, so a new test did not run. `touch` on the sources gave 679 tests. A local
green can be false. Several workers ran in parallel on the volume at that time.

## Done when

- [ ] A run of `scripts/verify-changed.sh` in worktree B after worktree A rebuilds every crate whose
      sources differ (for example a per-worktree source path in the container, or a target subdir
      per worktree); the cause is stated in this file.
- [ ] A check that fails on master: two worktrees, one changed test in B, the run in B reports it.
- [ ] AGENTS.md "Verifying" and the brief template say what to do while the fix is not in.

## How to check

The two-worktree check above, then full CI.
