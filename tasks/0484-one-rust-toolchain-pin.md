---
id: 0484
title: "One Rust toolchain pin for CI, local Docker and the Mac"
status: done
priority: p2
size: s
depends:
branch: t3/w100-b11
---

## Why

2026-12-10: `ci/Containerfile` uses rust 1.100.1, the local check image `deskd-dev-check` stayed on
1.100.0, and nobody knew until sdjournal 0.1.24 asked for 1.100.1. Three workers skipped
`scripts/verify-changed.sh` that day and no task was opened. Kind: tooling. Model: Sonnet.
Owner steps: `ci/Containerfile` is an owner file.

## Done when

- [x] `rust-toolchain.toml` with `channel = "1.100.1"` (and `rustfmt`, `clippy`) is the one pin; `ci/Containerfile` takes it (`ARG RUST_CHANNEL`, which ak passes from the toolchain file; owner edit). Done: the toolchain file. Open: the `ci/Containerfile` edit is the owner step (report b11).
- [x] `scripts/verify-changed.sh` runs in the CI image of this repository (the image ak builds from `ci/Containerfile`), not in `deskd-dev-check`; no second Containerfile.
- [x] `scripts/verify-changed.sh` first compares `rustc --version` in the image with the pin and stops with one line `image rustc X, need Y` (exit 3), before any build.
- [x] Test that fails on master: the script run with an image of another rustc prints that line and exits 3.

## How to check

`ak check fast`; `TARGET_VOLUME=lw-target-local sh scripts/verify-changed.sh` on a changed crate; full CI.
