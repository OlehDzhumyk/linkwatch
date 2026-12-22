---
id: 0592
title: "Platform seam: test code of lw-store, lw-session and lw-sense compiles for Windows"
status: done
priority: p2
size: s
depends: 0590
branch: t3/task-0592
---

## Why

Check of the stack 0583-0590 on 2026-12-21: the whole workspace compiles for macOS (library, binary and tests) and for Windows (library and binary). `cargo check --workspace --all-targets --target x86_64-pc-windows-msvc` gives 20 errors, all in test code: `lw-store` (4), `lw-session` (1), `lw-sense` (15). The tests call Unix-only API without `cfg(unix)`: `std::os::unix`, `PermissionsExt`, `FileExt::write_all_at`, `libc::EHOSTDOWN`. Cargo stops other jobs after the first failures, so more errors can show after the fix. Kind: refactor of tests, no golden change.

## Done when

- [x] `cargo check --workspace --all-targets` passes for `aarch64-apple-darwin` and `x86_64-pc-windows-msvc` with no warning.
- [x] A test that checks a Unix mode, owner or Linux error number is `cfg(unix)` or `cfg(target_os = "linux")`. No test is deleted or weakened; each gated test still runs on Linux.
- [x] Linux behaviour is unchanged; no `expect*.json` or `snapshot*.json` changes.
- [x] Owned files: `crates/lw-store/src/**`, `crates/lw-session/src/**`, `crates/lw-sense/src/**`, `crates/lw-sense/tests/**`

## How to check

Full CI on the CI host. The two `cargo check` lines above.

Rejects: a test that is removed to make the check pass; a gate on a test that has nothing Unix in it.

Model: Sonnet. Owner-only file: no.

Closed 2026-12-22: the rest of box 1 was task 0594. Both targets give 0 errors and 0 warnings on 9e5c96f3.
