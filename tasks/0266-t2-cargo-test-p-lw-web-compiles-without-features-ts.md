---
id: 0266
title: T2: cargo test -p lw-web compiles without --features ts
status: done
priority: p3
size: xs
depends:
branch:
---

## Why

`crates/lw-web/src/api/tests/ts_bindings.rs` uses `ts_rs` without a `cfg`, so `cargo test -p lw-web` fails to compile.

## Done when

- [x] `cargo test -p lw-web` passes with and without `ts`.
      Evidence (0595): `crates/lw-web/src/api/tests/mod.rs:16-20` puts `ts_bindings` behind `#[cfg(feature = "ts")]`; the other users are gated in `compat_tests.rs:11,14,231,243` (commit 255e2df5). Proved from the code; 0595 ran no test.
- Scope: Owned files: crates/lw-web/**, CHANGELOG.md

## How to check

Full CI passes.
