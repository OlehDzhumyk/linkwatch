---
id: 0109
title: G8: cargo-hack each-feature check
status: dropped
priority: p3
size: s
depends: 
branch: 
---

## Why

AGENTS.md requires `--no-default-features` to build. Each feature alone must build too.

## Done when

- [ ] CI runs `cargo hack check --each-feature`.
- [ ] It passes on master.

## How to check

Run `cargo hack check --each-feature` in Docker; exit 0.

## Dropped

Tooling that ak replaces (owner yes, 2026-12-21).
