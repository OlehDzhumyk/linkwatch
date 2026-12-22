---
id: 0594
title: "Platform seam: test code of lw-run, lw-check and lw-web compiles for Windows"
status: done
priority: p2
size: s
depends: 0592
branch: t3/task-0594
---

## Why

Task 0592 made the tests of `lw-store`, `lw-session` and `lw-sense` compile for Windows. `cargo check --workspace --all-targets --keep-going --target x86_64-pc-windows-msvc` still gives 12 errors in test code: `lw-run` (8: `src/tests/meta_fill.rs:5,22`, `level_task/cache_tests.rs:101,118`, `hot_add_tests.rs:114`), `lw-check` (3: `host/tests.rs:218`, `host.rs:361`, `lang_tests.rs:33`), `lw-web` (1: `key_tests.rs:402`). Warnings can show after the fix. Kind: refactor of tests, no golden change.

## Done when

- [x] `cargo check --workspace --all-targets` passes for `aarch64-apple-darwin` and `x86_64-pc-windows-msvc` with no warning.
- [x] A test that checks a Unix mode, owner, symlink or Linux error number is `cfg(unix)` (plain `#[cfg(test)]` stays on the module: clippy allows `unwrap` in tests only there). No test is deleted or weakened; each gated test still runs on Linux.
- [x] Linux behaviour is unchanged; no `expect*.json` or `snapshot*.json` changes.
- [x] Owned files: `crates/lw-run/src/**`, `crates/lw-check/src/**`, `crates/lw-web/src/**`

## How to check

Full CI on the CI host. The two `cargo check` lines above.

Rejects: a test that is removed to make the check pass; a gate on a test that has nothing Unix in it.

Model: Opus 5.6 (owner 2026-12-22). Owner-only file: no.
