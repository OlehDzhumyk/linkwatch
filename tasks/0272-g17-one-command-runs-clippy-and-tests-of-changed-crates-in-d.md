---
id: 0272
title: G17: one command runs clippy and tests of changed crates in Docker, short output
status: done
priority: p1
size: s
depends:
branch: t3/verify-changed-crates
---

## Why

Owner, 2026-12-06 (do now; an exception to the freeze of rule 12). The fast check must show what
fails in CI for changed crates. Today `scripts/verify-fast.sh` runs no tests and skips clippy on
macOS.

## Done when

- [x] One command runs clippy (`-D warnings`) and the tests of the crates changed against the base, in Docker, also on macOS.
- [x] Output is short: result, first errors, path of the full log. Exit code is not 0 on a failure.
- [x] A change that cannot be mapped to a crate (workspace manifest, lock file, root `src/` or `tests/`) still gets checked; show each case.
- [x] It waits for the `ak heavy` slot limit.
- [x] A broken lint and a broken test each make it fail (show the output).
- [x] Time is measured (cold and warm). The task says: Stop hook, or only before the report, and why.
- [x] Owned files: scripts/verify-changed.sh, scripts/verify-changed.test.sh, docs/process/coordinator.md, AGENTS.md, CHANGELOG.md, tasks/*.md, scripts/ci.sh (one line: run the test)

## How to check

Run the command on a branch with a deliberate fault, then on a clean branch.

## Result

`scripts/verify-changed.sh`; tests: `sh scripts/verify-changed.test.sh` (`scripts/ci.sh` runs them; the
GitHub workflow does not). Measured on the development Mac, 2026-12-06: empty target volume and
whole workspace 101 s (crate registry already cached); warm 14 s (no source change), 23 s (one leaf
crate), 46 s (`lw-model`, all 17 crates). The wait for an `ak heavy` slot comes on top.
Run it before the report, not in a Stop hook: the hook limit is 120 s, a cold run leaves 19 s of
margin, and a slot wait has no useful bound. A Stop hook would also run after every turn.
