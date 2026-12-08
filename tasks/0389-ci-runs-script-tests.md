---
id: 0389
title: CI runs verify-linkwatch.test.sh; GitHub CI runs the same script tests
status: todo
priority: p3
size: xs
depends:
branch:
---

## Why

N2, answered by the agent-kit thread 2026-12-08. `scripts/verify-linkwatch.test.sh` runs in no CI.
Device CI runs `sh scripts/ci.sh --in-place` in a container with no `ak`, so an `ak check` gate does
not run there. `.github/workflows/ci.yml:94` runs `guard.test.sh` and `verify-changed.test.sh` only;
`scripts/ci.sh:210-213` also runs `test-handoff-check.sh` and `test-decision-log.sh`.

Kind: CI change (gate path; brief needs `Gate changes allowed:`). Model: Haiku or Sonnet.

## Done when

- [ ] `scripts/ci.sh` step "agent hook and script tests" runs `sh scripts/verify-linkwatch.test.sh`.
- [ ] `.github/workflows/ci.yml` matching step runs the same list as `ci.sh` (incl. the two missing tests).
- [ ] Each added script runs green in the CI container (needs only `sh`, `python3`).

## How to check

Full CI on the CI host; the log shows each script line.
