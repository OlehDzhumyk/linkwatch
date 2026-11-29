---
id: 0124
title: S1: typed analyzer stages replace the 40-field IfAcc
status: todo
priority: p1
size: l
depends: 0115
branch: 
---

## Why

The analyzer keeps its state in one struct with about 40 fields. A change in one stage can break another (ARCHITECTURE.md, P3).

## Done when

- [ ] Stages are typed functions: ingest, episodes, cross_path, attribute, iface_report.
- [ ] `cause` is a `Verdict`, not an `Option`.
- [ ] `Finding` has no `Default`.
- [ ] No golden file changes (pure refactor); each stage has unit tests.

## How to check

`TARGET_VOLUME=lw-target-<task> scripts/ci.sh --docker` passes. `git diff` shows no golden file change.
