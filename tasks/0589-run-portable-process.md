---
id: 0589
title: Platform seam: service notice, signals and file owner of lw-run per OS
status: done
priority: p2
size: s
depends: 0588
branch:
---

## Why

`lw-run` compiles for macOS after 0588. On Windows `sd-notify` fails, then 14 errors follow. Design: section 3.4 of `docs/design/platform-seam.md`. Kind: refactor, no golden change.

## Done when

- [x] `sd-notify` is a Linux target dependency behind one small module, `crates/lw-run/src/service_notice.rs`; the 4 calls (ready, 2 watchdog, stopping) stay.
- [x] Signals: Unix as now; another OS stops on ctrl-c.
- [x] Mode, owner and inode calls (`mark_intake.rs`, `level_task.rs`, `level_task/cache.rs`) are behind `cfg(unix)`; `fchown` stays on the open file.
- [x] The host name comes from one function of `lw-sense`.
- [x] `lw-run` and `lw-web` pass `cargo check` for both targets with no warning.
- [x] Linux behaviour is unchanged; no `expect*.json` or `snapshot*.json` changes.
- [x] Owned files: `crates/lw-run/Cargo.toml`, `crates/lw-run/src/session_run.rs`, `crates/lw-run/src/background.rs`, `crates/lw-run/src/lib.rs`, `crates/lw-run/src/service_notice.rs`, `crates/lw-run/src/mark_intake.rs`, `crates/lw-run/src/level_task.rs`, `crates/lw-run/src/level_task/cache.rs`, `crates/lw-sense/src/host.rs`, `crates/lw-sense/src/host/**`, `Cargo.lock`

## How to check

Full CI on the CI host. `--no-default-features` passes.

Rejects: a lost `sd_notify` call; an owner change by path in place of the open file.

Model: Sonnet. Owner-only file: no.

Closed 2026-12-22: `cargo check --workspace --all-targets` on 9e5c96f3 gives 0 errors and 0 warnings for aarch64-apple-darwin and x86_64-pc-windows-msvc.
