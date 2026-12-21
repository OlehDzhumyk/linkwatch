---
id: 0590
title: Platform seam: lw-check and the binary compile for macOS and Windows
status: doing
priority: p2
size: s
depends: 0589
branch: t3/task-0590
---

## Why

The last Windows errors are 1 line of `lw-check` and 13 errors in `src/journal_log.rs` and `src/cli/level.rs`. Design: section 3.5 of `docs/design/platform-seam.md`. The check items per platform are task 0409. Kind: refactor, no golden change.

## Done when

- [ ] `crates/lw-check/src/net.rs`: the ping group check is a Linux module; another OS gives `None`. `nix` is a Linux target dependency.
- [ ] `src/journal_log.rs` and `src/cli/level.rs`: device, inode, mode and owner calls are behind `cfg(unix)`. Without them `under_journald` is false.
- [ ] On an OS that is not Linux `run` stops at the start with a clear message and records no session. Tasks 0407 and 0408 remove this per OS.
- [ ] On Windows `level` refuses to change the config file with a clear message: it cannot keep the owner and the rights.
- [ ] `cargo check` of the whole workspace passes for both targets with no warning.
- [x] Linux behaviour is unchanged; no `expect*.json` or `snapshot*.json` changes.
- [x] Owned files: `crates/lw-check/Cargo.toml`, `crates/lw-check/src/net.rs`, `crates/lw-check/src/net/**`, `src/main.rs`, `src/journal_log.rs`, `src/cli/level.rs`, `Cargo.lock`

Review notes (0404 r2): put the non-Linux `run` refusal in a small `lw-run` helper that `run` and the binary call. `dispatch` in `src/main.rs` is at 77 of 80 lines. Use `if !cfg!(..)`, not `#[cfg]` on `Cmd::Run` (dead code). The `level` refusal on Windows runs before the root check in `set_configured`.

## How to check

Full CI on the CI host. `--no-default-features` passes.

Rejects: a session recorded on an OS with no observer; a `check` item that says OK for something that it did not read.

Model: Sonnet. Owner-only file: no.
