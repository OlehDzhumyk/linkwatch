---
id: 0117
title: W5: lw-store crate (writer imports config::Storage and live::Live)
status: todo
priority: p1
size: m
depends: 0116
branch: 
---

## Why

Layers must be enforced by the compiler (ADR 0007), not by convention. Step: Cut the imports from the store writer to `config::Storage` and `live::Live`. Then make `lw-store`.

## Done when

- [ ] Cut the imports from the store writer to `config::Storage` and `live::Live`.
- [ ] `cargo test` passes; no `expect*.json` or `snapshot*.json` file changes.
- [ ] `--no-default-features` build passes.
- [ ] Size ratchet baseline is updated with `--rekey` after the pure move.
- [ ] Update the ast-grep rule globs (`rules/*.yml`) and `CORE_MODULES` in `tools/check-rule-globs.py` to the new crate paths; `python3 tools/check-rule-globs.py` passes.
- [ ] A pure move carries no `Baseline-change:` trailer: a re-key is not growth.

## How to check

`TARGET_VOLUME=lw-target-<task> scripts/ci.sh --docker` passes. `git diff` shows no golden file change.
