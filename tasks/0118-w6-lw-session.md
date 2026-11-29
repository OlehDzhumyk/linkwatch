---
id: 0118
title: W6: lw-session crate
status: todo
priority: p1
size: m
depends: 0117
branch: 
---

## Why

Layers must be enforced by the compiler (ADR 0007), not by convention. Step: Move `session` (the only session loader) into `lw-session`.

## Done when

- [ ] Move `session` (the only session loader) into `lw-session`.
- [ ] `cargo test` passes; no `expect*.json` or `snapshot*.json` file changes.
- [ ] `--no-default-features` build passes.
- [ ] Size ratchet baseline is updated with `--rekey` after the pure move.
- [ ] Update the ast-grep rule globs (`rules/*.yml`) and `CORE_MODULES` in `tools/check-rule-globs.py` to the new crate paths; `python3 tools/check-rule-globs.py` passes.
- [ ] A pure move carries no `Baseline-change:` trailer: a re-key is not growth.

## How to check

`TARGET_VOLUME=lw-target-<task> scripts/ci.sh --docker` passes. `git diff` shows no golden file change.
