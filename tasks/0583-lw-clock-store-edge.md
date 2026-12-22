---
id: 0583
title: Platform seam: crate lw-clock; lw-store no longer depends on lw-sense
status: done
priority: p2
size: m
depends:
branch: t3/task-0583
---

## Why

The edge `lw-store` -> `lw-sense` pulls `netlink-sys` into most of the workspace, so nothing above it compiles for macOS or Windows. Design: section 5 of `docs/design/platform-seam.md`. Replaces 0543. Kind: refactor, no golden change.

## Done when

- [x] New crate `lw-clock` (layer `adapters`): `mono_ns`, `boot_ns`, `boot_id`; `nix` only on Unix. `lw_sense::clock` re-exports it. The two copies of the boot id are gone.
- [x] `store::open` takes the sync check as a required callback (`Arc<dyn Fn() -> bool + Send + Sync>`), and each retention pass calls it. `crates/lw-run/src/session_run.rs` passes `Arc::new(|| lw_sense::host::clock_synced() == Some(true))`.
- [x] A test: the callback gives false at open and true later, and the next pass reads "in sync".
- [x] `retention/sync.rs` is deleted; each row of its test exists in the test of `crates/lw-sense/src/host/clock.rs`.
- [x] `cargo tree -p lw-store` shows no `lw-sense`, `netlink-sys`, `zbus` or `sdjournal`.
- [x] `tests/layers.rs`, ARCHITECTURE sections 3.0 and 3.4, CONTRACTS and the root `Cargo.toml` name the new crate and edge.
- [x] Linux behaviour is unchanged; no `expect*.json` or `snapshot*.json` changes.
- [x] Owned files: `crates/lw-clock/**`, `crates/lw-store/Cargo.toml`, `crates/lw-store/src/**`, `crates/lw-sense/Cargo.toml`, `crates/lw-sense/src/clock.rs`, `crates/lw-sense/src/host/clock.rs`, `crates/lw-run/Cargo.toml`, `crates/lw-run/src/**`, `crates/lw-web/src/api/tests/sessions.rs`, `tests/layers.rs`, `Cargo.toml`, `Cargo.lock`, `docs/ARCHITECTURE.md`, `docs/CONTRACTS.md`

## How to check

Full CI on the CI host. `--no-default-features` passes.

Rejects: a default, a constant or a value read once at open as the sync check, in code that is not test code (age deletion would stop on Linux with no sign).

Model: Opus (retention risk). Owner-only file: no.

Closed 2026-12-22: merged as f3272a00.
