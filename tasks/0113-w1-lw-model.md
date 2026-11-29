---
id: 0113
title: W1: lw-model crate (Msg, freq_to_channel, subnet_cidr; ts feature)
status: todo
priority: p1
size: m
depends: 
branch: 
---

## Why

Layers must be enforced by the compiler (ADR 0007), not by convention. Step: Move `Msg`, `freq_to_channel` and `subnet_cidr` into `lw-model`. ts-rs sits behind a `ts` feature.

## Done when

- [ ] Move `Msg`, `freq_to_channel` and `subnet_cidr` into `lw-model`.
- [ ] `cargo test` passes; no `expect*.json` or `snapshot*.json` file changes.
- [ ] `--no-default-features` build passes.
- [ ] Size ratchet baseline is updated with `--rekey` after the pure move.

## How to check

`TARGET_VOLUME=lw-target-<task> scripts/ci.sh --docker` passes. `git diff` shows no golden file change.
