---
id: 0117
title: W5: lw-store crate (writer imports config::Storage and live::Live)
status: blocked
priority: p1
size: m
depends: 0116
branch: t3/target-architecture-one-pass
---

## Why

Layers must be enforced by the compiler (ADR 0007), not by convention. Step: Cut the imports from the store writer to `config::Storage` and `live::Live`. Then make `lw-store`.

Done in task 0213, in place: the crate is made and the imports are cut, but the files with a
baseline key stay in `src/` (`tools/**` was closed for 0213). Open: the move to `crates/<name>/src/`
with `update --rekey` on both baselines. The rule globs need no update: W11 removed the rules.

## Done when

- [x] Cut the imports from the store writer to `config::Storage` and `live::Live`.
- [x] `cargo test` passes; no `expect*.json` or `snapshot*.json` file changes.
- [x] `--no-default-features` build passes.
- [ ] Size ratchet baseline is updated with `--rekey` after the pure move.
- [ ] Update the ast-grep rule globs (`rules/*.yml`) and `CORE_MODULES` in `tools/check-rule-globs.py` to the new crate paths; `python3 tools/check-rule-globs.py` passes.
- [x] A pure move carries no `Baseline-change:` trailer: a re-key is not growth.

## How to check

`TARGET_VOLUME=lw-target-<task> scripts/ci.sh --docker` passes. `git diff` shows no golden file change.
