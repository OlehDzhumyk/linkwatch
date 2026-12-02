---
id: 0164
title: D1: delete the core-no-tokio ast-grep rule (Cargo enforces it)
status: done
priority: p2
size: xs
depends: 
branch: t3/remove-core-no-tokio-rule
---

## Why

Opus review 2026-12-02, subtraction. `rules/core-no-tokio.yml` and its rule test: tokio is not a
dependency of `lw-model` or `lw-core`, so `tokio::...` does not compile (ADR 0007). The compiler
already enforces it. Model: Sonnet. Kind: refactor.

## Done when

- [x] The rule file and its test are deleted; `tools/check-rule-globs.py` and the ast-grep step in `scripts/ci.sh` and CI pass.
- [x] `docs/adr/0008-deterministic-gates.md` and `docs/CONTRACTS.md` no longer list the rule (task 0156 item 3 edits the same ADR: do it together if 0156 is open).
- [x] Count of lines deleted in the report. Full CI passes.

## How to check

`TARGET_VOLUME=lw-target-0164 scripts/ci.sh --docker` passes.
