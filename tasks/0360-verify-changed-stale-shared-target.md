---
id: 0360
title: "verify-changed can pass on stale binaries when worktrees share lw-target-local"
status: doing
priority: p1
size: s
depends:
branch: t3/task-0360-on-base
---

## Why

0352 worker report (2026-12-07): all worktrees mount the same volume `lw-target-local` at the
same source path in the container. One run printed `tests: ok` (678 tests) but did not rebuild
`lw-support-report`, so a new test did not run. `touch` on the sources gave 679 tests. A local
green can be false. Several workers ran in parallel on the volume at that time.

## Cause

Cargo decides freshness by file time, not by content: it rebuilds a crate only when a source file is
newer than the crate's dep-info file in the target dir. Every worktree built into the same `/target`,
and `tar` keeps the host file times. So a file that B wrote before A's last build looks older than
A's artifact, and B runs A's binary. A source path per worktree in the container does not help:
Cargo gives a workspace crate the same identity at every path. Reproduced 2026-12-07 with two copies
of a one-crate workspace at `/tmp/a` and `/tmp/b` and one `CARGO_TARGET_DIR`: B had a second,
failing test with an older file time, and `cargo test` in B printed `1 passed`.

## Done when

- [ ] A run of `scripts/verify-changed.sh` in worktree B after worktree A rebuilds every crate whose
      sources differ (for example a per-worktree source path in the container, or a target subdir
      per worktree); the cause is stated in this file.
- [ ] A check that fails on master: two worktrees, one changed test in B, the run in B reports it.
- [ ] AGENTS.md "Verifying" and the brief template say what to do while the fix is not in.

## How to check

The two-worktree check (about 3 minutes, local Docker), then full CI. Run it from the repo root.
B writes a failing test before A builds. With `ref=b21bab6` B says `tests: ok` (the defect). With
`ref=HEAD` B must name `two_worktrees_boom` and exit 1.

```sh
ref=HEAD
d=$(mktemp -d)
for t in a b; do git worktree add -q --detach "$d/$t" "$ref"; done
printf '\n#[cfg(test)]\n#[test]\nfn two_worktrees_boom() {\n    assert!(false);\n}\n' >>"$d/b/crates/lw-speed/src/lib.rs"
printf '\n// worktree A\n' >>"$d/a/crates/lw-speed/src/lib.rs"
for t in a b; do TARGET_VOLUME=lw-target-local sh "$d/$t/scripts/verify-changed.sh" --base HEAD; echo "$t: exit $?"; done
for t in a b; do git worktree remove --force "$d/$t"; done
```

## Results (2026-12-07)

- `ref=b21bab6`: A `tests: ok`, 185 passed; B `tests: ok`, 185 passed, exit 0 (the defect).
- With the fix: A `tests: ok`, 185 passed; B `test two_worktrees_boom ... FAILED`, exit 1.
- Second run in A with no change: 7 s, 0 `Compiling`/`Checking` lines.
- A and B started at the same second: A ok, B failed on its test (177 s each).
- B after `git worktree move`: full build (525 lines), still failed on its test; its old folder
  was removed. A folder that a running process held with `flock` stayed until the process ended.
- Cost: 3.9 GB per worktree for these 5 crates. The old shared `debug/` folder (15 GB) stays in
  the volume; only `scripts/ci.sh --docker` with this volume uses it.

## Not covered

- `scripts/ci.sh --docker` builds every worktree into one folder too (same defect). The device CI
  (`ak ci remote`) is not affected: it touches every file before the build.
- No automatic test: `scripts/verify-changed.test.sh` has no Docker.
