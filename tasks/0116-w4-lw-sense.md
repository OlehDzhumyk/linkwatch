---
id: 0116
title: W4: lw-sense crate (probes, netlink, sysfs)
status: todo
priority: p1
size: m
depends: 0115
branch: 
---

## Why

Layers must be enforced by the compiler (ADR 0007), not by convention. Step: Move `probe`, `link`, `wifi`, `host` and `lan` into `lw-sense`.

## Done when

- [ ] Move `probe`, `link`, `wifi`, `host` and `lan` into `lw-sense`.
- [ ] `cargo test` passes; no `expect*.json` or `snapshot*.json` file changes.
- [ ] `--no-default-features` build passes.
- [ ] Size ratchet baseline is updated with `--rekey` after the pure move.

## How to check

`TARGET_VOLUME=lw-target-<task> scripts/ci.sh --docker` passes. `git diff` shows no golden file change.
