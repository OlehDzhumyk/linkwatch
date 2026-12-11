---
id: 0253
title: R6e: the layer test keeps lw-core below lw-config (review 6)
status: done
priority: p2
size: xs
depends:
branch: t3/layer-test-core-below-config
---

## Why

Opus review 6, architecture should-fix. `tests/layers.rs:18` puts `lw-core` and `lw-config` in one rank, so
`lw-core -> lw-config` passes, and a pure core could call config file IO. ARCHITECTURE §3.0 puts config
above core. Split the rank (`core`, then `config`) and add a bad-graph row for the edge. Fix the comment
"the only copy of the order" (`layers.rs:15`): the diagram and the prose list in §3.0 are copies too;
say the test is the enforced one.

Model: Sonnet. Kind: architecture test.

## Done when

- [x] The bad-graph row `lw-core -> lw-config` fails; master passes. Full CI passes.

## How to check

`TARGET_VOLUME=lw-target-0253 scripts/ci.sh --docker`.
Files you own: `tests/layers.rs`, `docs/ARCHITECTURE.md`, `tasks/done/0253-*.md`.

