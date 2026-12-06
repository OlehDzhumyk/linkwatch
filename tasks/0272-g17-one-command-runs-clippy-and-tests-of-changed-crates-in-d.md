---
id: 0272
title: G17: one command runs clippy and tests of changed crates in Docker, short output
status: todo
priority: p1
size: s
depends:
branch:
---

## Why

Owner, 2026-12-06 (do now; an exception to the freeze of rule 12). The fast check must show what
fails in CI for changed crates. Today `scripts/verify-fast.sh` runs no tests and skips clippy on
macOS.

## Done when

- [ ] One command runs clippy (`-D warnings`) and the tests of the crates changed against the base, in Docker, also on macOS.
- [ ] Output is short: result, first errors, path of the full log. Exit code is not 0 on a failure.
- [ ] A change that cannot be mapped to a crate (workspace manifest, lock file, root `src/` or `tests/`) still gets checked; show each case.
- [ ] It waits for the `ak heavy` slot limit.
- [ ] A broken lint and a broken test each make it fail (show the output).
- [ ] Time is measured (cold and warm). The task says: Stop hook, or only before the report, and why.
- [ ] Owned files: scripts/verify-changed.sh, scripts/verify-changed.test.sh, docs/process/coordinator.md, AGENTS.md, CHANGELOG.md, tasks/*.md

## How to check

Run the command on a branch with a deliberate fault, then on a clean branch.
