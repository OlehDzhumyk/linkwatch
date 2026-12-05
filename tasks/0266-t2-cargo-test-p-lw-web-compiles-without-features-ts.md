---
id: 0266
title: T2: cargo test -p lw-web compiles without --features ts
status: todo
priority: p3
size: xs
depends:
branch:
---

## Why

`crates/lw-web/src/api/tests/ts_bindings.rs` uses `ts_rs` without a `cfg`, so `cargo test -p lw-web` fails to compile.

## Done when

- [ ] `cargo test -p lw-web` passes with and without `ts`.
- [ ] Owned files: crates/lw-web/**, CHANGELOG.md

## How to check

Full CI passes.
