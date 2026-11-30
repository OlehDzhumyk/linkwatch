---
id: 0120
title: W8: lw-run crate (run imports web: move wiring to the bin)
status: todo
priority: p1
size: m
depends: 0119
branch: 
---

## Why

Layers must be enforced by the compiler (ADR 0007), not by convention. Step: Cut the import from `run` to `web`. The binary does the wiring. Then make `lw-run`.

## Done when

- [ ] Cut the import from `run` to `web`.
- [ ] `cargo test` passes; no `expect*.json` or `snapshot*.json` file changes.
- [ ] `--no-default-features` build passes.
- [ ] Size ratchet baseline is updated with `--rekey` after the pure move.
- [ ] Update the ast-grep rule globs (`rules/*.yml`) and `CORE_MODULES` in `tools/check-rule-globs.py` to the new crate paths; `python3 tools/check-rule-globs.py` passes.
- [ ] A pure move carries no `Baseline-change:` trailer: a re-key is not growth.

## How to check

`TARGET_VOLUME=lw-target-<task> scripts/ci.sh --docker` passes. `git diff` shows no golden file change.
