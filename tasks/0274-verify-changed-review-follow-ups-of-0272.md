---
id: 0274
title: verify-changed: review follow-ups of 0272
status: todo
priority: p2
size: s
depends:
branch:
---

## Why

Cross-model review of 0272, 2026-12-06: no must-fix is open; these gaps are.

## Done when

- [ ] Shallow clone: `origin/master` without a merge-base does not give "nothing to compile".
- [ ] A test fails if cross-crate `git mv` drops the source crate, and if a failed phase gives exit 0.
- [ ] A failed `tar` on the source side of the copy fails the run (also in scripts/ci.sh).
- [ ] A renamed UI user crate selects the whole workspace.
- [ ] The task or the script says which single-feature sets and no-default tests are not run.

## How to check

`sh scripts/verify-changed.test.sh`
