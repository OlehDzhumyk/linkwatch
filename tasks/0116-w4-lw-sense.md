---
id: 0116
title: W4: lw-sense crate (probes, netlink, sysfs)
status: done
priority: p1
size: m
depends: 0115
branch: t3/w4-lw-sense-crate-split
---

## Why

Layers must be enforced by the compiler (ADR 0007), not by convention. Step: Move `probe`, `link`, `wifi`, `host` and `lan` into `lw-sense`.

## Done when

- [x] Move `probe`, `link`, `wifi`, `host` and `lan` into `lw-sense`.
- [x] `cargo test` passes; no `expect*.json` or `snapshot*.json` file changes.
- [x] `--no-default-features` build passes.
- [x] Size ratchet baseline is updated with `--rekey` after the pure move.
- [x] Update the ast-grep rule globs (`rules/*.yml`) and `CORE_MODULES` in `tools/check-rule-globs.py` to the new crate paths; `python3 tools/check-rule-globs.py` passes.
- [x] A pure move carries no `Baseline-change:` trailer: a re-key is not growth.

## How to check

`TARGET_VOLUME=lw-target-<task> scripts/ci.sh --docker` passes. `git diff` shows no golden file change.
