---
id: 0119
title: W7: extension crates (router/advice imports wifi)
status: todo
priority: p1
size: l
depends: 0118
branch: 
---

## Why

Layers must be enforced by the compiler (ADR 0007), not by convention. Step: Cut the import from `router/advice` to `wifi`. Then make one crate per extension: router, notify, site, security, speed.

## Done when

- [ ] Cut the import from `router/advice` to `wifi`.
- [ ] `cargo test` passes; no `expect*.json` or `snapshot*.json` file changes.
- [ ] `--no-default-features` build passes.
- [ ] Size ratchet baseline is updated with `--rekey` after the pure move.

## How to check

`TARGET_VOLUME=lw-target-<task> scripts/ci.sh --docker` passes. `git diff` shows no golden file change.
