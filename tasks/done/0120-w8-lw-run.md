---
id: 0120
title: W8: lw-run crate (run imports web: move wiring to the bin)
status: done
priority: p1
size: m
depends: 0119
branch: t3/target-architecture-one-pass
---

## Why

Layers must be enforced by the compiler (ADR 0007), not by convention. Step: Cut the import from `run` to `web`. The binary does the wiring. Then make `lw-run`.

Done in task 0213: first in place, then moved to `crates/<name>/src/` with a re-key of both
baselines (commits `0213 move`). The rule globs need no update: W11 removed the rules.

## Done when

- [x] Cut the import from `run` to `web`.
- [x] `cargo test` passes; no `expect*.json` or `snapshot*.json` file changes.
- [x] `--no-default-features` build passes.
- [x] Size ratchet baseline is updated with `--rekey` after the pure move.
- [x] Update the ast-grep rule globs (`rules/*.yml`) and `CORE_MODULES` in `tools/check-rule-globs.py` to the new crate paths; `python3 tools/check-rule-globs.py` passes.
- [x] A pure move carries no `Baseline-change:` trailer: a re-key is not growth.

## How to check

`TARGET_VOLUME=lw-target-<task> scripts/ci.sh --docker` passes. `git diff` shows no golden file change.
