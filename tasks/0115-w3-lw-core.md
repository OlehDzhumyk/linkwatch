---
id: 0115
title: W3: lw-core crate (cut compare->session, move golden and perf tests out)
status: done
priority: p1
size: l
depends: 0114
branch: t3/lw-core-crate-extraction
---

## Why

Layers must be enforced by the compiler (ADR 0007), not by convention. Step: Cut the import from `compare` to `session`. Move the golden and perf tests out of the core crate. Then make `lw-core`.

## Done when

- [x] Cut the import from `compare` to `session`.
- [x] `cargo test` passes; no `expect*.json` or `snapshot*.json` file changes.
- [x] `--no-default-features` build passes.
- [x] Size ratchet baseline is updated with `--rekey` after the pure move.
- [x] Update the ast-grep rule globs (`rules/*.yml`) and `CORE_MODULES` in `tools/check-rule-globs.py` to the new crate paths (done: `CORE_MODULES` went away, `CORE_CRATES` lists lw-core); `python3 tools/check-rule-globs.py` passes.
- [x] A pure move carries no `Baseline-change:` trailer: a re-key is not growth.

## How to check

`TARGET_VOLUME=lw-target-<task> scripts/ci.sh --docker` passes. `git diff` shows no golden file change.
