---
id: 0111
title: G10: cargo-mutants weekly report, then diff gate on core files
status: dropped
priority: p3
size: m
depends: 
branch: 
---

## Why

Tests that cannot fail give false safety. Mutation testing finds them.

## Done when

- [ ] A weekly job runs cargo-mutants and publishes a report.
- [ ] A `--in-diff` gate runs on changes to core files.
- [ ] Surviving mutants in core are listed as tasks or fixed.

## How to check

Run `cargo mutants --in-diff` on a branch with a core change.

## Dropped

Tooling that ak replaces (owner yes, 2026-12-21).
