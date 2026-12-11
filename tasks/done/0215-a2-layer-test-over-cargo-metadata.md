---
id: 0215
title: A2: a test over `cargo metadata` fails when a crate depends on a higher layer (ADR 0007, check born from review)
status: done
priority: p2
size: s
depends: 
branch: t3/linkwatch-task-0215
---

## Why

R1 (task 0213 review): the crate graph matches `docs/ARCHITECTURE.md` §3.0, but nothing checks the
dependency lists. A change that adds `lw-web` to `lw-run`, or `lw-config` to `lw-store`, compiles.
The docs now say these rules are "review only". This test is the missing half of ADR 0007. Decided
by the coordinator for the owner, 2026-12-03 (check born from review, allowed under the freeze).

Write the layer order once (model < core/config < adapters < live < extensions < services <
surfaces < binary, as in ARCHITECTURE §3.0) and a Rust test (in the root package or a small
`xtask`-free test crate) that reads `cargo metadata --no-deps` and fails on an upward edge, on a
pure crate that takes tokio, and on a new crate that is in no layer. Normal and dev dependencies
both count. Update ARCHITECTURE §3.0 so the rules move from "review only" to "test".

Model: Sonnet. Kind: architecture test.

## Done when

- [x] The test fails on a known-bad graph (shown: one edge added in a scratch commit) and passes on master. Docs updated. Full CI passes.

## How to check

`TARGET_VOLUME=lw-target-0215 scripts/ci.sh --docker`.
Files you own: `tests/**` or one new test file in the root package, `Cargo.toml` (dev-dependencies only), `docs/ARCHITECTURE.md`, `docs/adr/0007-*.md`, `CHANGELOG.md`, `tasks/done/0215-*.md`.
