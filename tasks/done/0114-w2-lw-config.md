---
id: 0114
title: W2: lw-config crate (cut config<->classify, config->router, config->check)
status: done
priority: p1
size: m
depends: 0113
branch: t3/workspace-lw-model-lw-config
---

## Why

Layers must be enforced by the compiler (ADR 0007), not by convention. Step: Cut the cycle between `config` and `classify`, and the imports from `config` to `router` and `check`. Then make `lw-config`.

## Done when

- [x] Cut the cycle between `config` and `classify`, and the imports from `config` to `router` and `check`.
- [x] `cargo test` passes; no `expect*.json` or `snapshot*.json` file changes.
- [x] `--no-default-features` build passes.
- [x] Size ratchet baseline is updated with `--rekey` after the pure move.
- [x] Update the ast-grep rule globs (`rules/*.yml`) and `CORE_MODULES` in `tools/check-rule-globs.py` to the new crate paths; `python3 tools/check-rule-globs.py` passes.
- [x] A pure move carries no `Baseline-change:` trailer: a re-key is not growth.

## How to check

`TARGET_VOLUME=lw-target-<task> scripts/ci.sh --docker` passes. `git diff` shows no golden file change.
