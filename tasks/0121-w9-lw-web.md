---
id: 0121
title: W9: lw-web crate
status: todo
priority: p1
size: m
depends: 0120
branch: 
---

## Why

Layers must be enforced by the compiler (ADR 0007), not by convention. Step: Move `web` and `support_report` into `lw-web`.

## Done when

- [ ] Move `web` and `support_report` into `lw-web`.
- [ ] `cargo test` passes; no `expect*.json` or `snapshot*.json` file changes.
- [ ] `--no-default-features` build passes.
- [ ] Size ratchet baseline is updated with `--rekey` after the pure move.
- [ ] Update the ast-grep rule globs (`rules/*.yml`) and `CORE_MODULES` in `tools/check-rule-globs.py` to the new crate paths; `python3 tools/check-rule-globs.py` passes.
- [ ] A pure move carries no `Baseline-change:` trailer: a re-key is not growth.

## How to check

`TARGET_VOLUME=lw-target-<task> scripts/ci.sh --docker` passes. `git diff` shows no golden file change.
