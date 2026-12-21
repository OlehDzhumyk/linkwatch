---
id: 0584
title: Platform seam: file mode, free space and random salt of lw-store on every OS
status: doing
priority: p2
size: s
depends: 0583
branch: t3/task-0584
---

## Why

After 0583 `lw-store` compiles for macOS, but Windows gives 6 errors in 3 files. Design: section 3.2 of `docs/design/platform-seam.md`. Kind: refactor, no golden change.

## Done when

- [ ] File and directory modes (`addr_salt.rs`, `evidence/mod.rs`) are behind `cfg(unix)`; on Unix the modes are the same as before.
- [ ] The salt comes from `getrandom`, not from `/dev/urandom`.
- [ ] `free_bytes` gives `None` on an OS without `statvfs`; `nix` is a `cfg(unix)` dependency.
- [ ] The 13 crates of stage A (with `lw-clock`) pass `cargo check` for both targets with no warning.
- [ ] Linux behaviour is unchanged; no `expect*.json` or `snapshot*.json` changes.
- [ ] Owned files: `crates/lw-store/Cargo.toml`, `crates/lw-store/src/addr_salt.rs`, `crates/lw-store/src/disk.rs`, `crates/lw-store/src/evidence/mod.rs`, `Cargo.lock`

## How to check

Full CI on the CI host. `--no-default-features` passes.

Rejects: a Unix mode that changed or a mode test that changed; a free-space value that is not `None` when it was not read.

Model: Sonnet. Owner-only file: no.
