---
id: 0543
title: Cut the lw-store to lw-sense edge (25 lines of clock code and two chrony checks)
status: dropped
priority: p2
size: s
depends: 0540
branch:
---

## Why

Audit 2026-12 (neon arch f2): `lw-store` depends on `lw-sense` only for `clock::boot_ns()` and two chrony checks (`crates/lw-store/Cargo.toml:15`, `crates/lw-store/src/retention/sync.rs:15-19`). That edge pulls the Linux-only crates (`netlink-sys`, `zbus`, `sdjournal`) into 10 of 17 crates. Task 0404 (macOS and Windows compile check) needs the edge gone first. Kind: refactor, no golden change. Evidence: `.git/handover/audit-2026-12/out-neon-arch.md`.

## Blocked (coordinator 2026-12-20)

The worker stopped with no code (`.git/handover/report-0543.md`). `lw-store` uses `mono_ns` and `boot_ns`; `lw-model` is pure; `lw-sense` may not import `lw-store`; the chrony code is also used by `lw-sense/src/host.rs`, `lw-run/src/session_run.rs` and `lw-check`. One place for each function needs a new small crate (for example `lw-clock`, over `nix`) and an injected sync probe wired in `lw-run`. This is a design choice: decide it inside task 0404 (platform seam) with a short spec (Opus), not as a separate refactor. Decision (coordinator, owner may revert).

## Done when

- [ ] `lw-store` does not depend on `lw-sense`. `boot_ns()` moves to a place both can use (`lw-model` or a small file in `lw-store` over `nix`); the chrony checks move to the caller in `lw-run` or to `lw-store` behind a trait.
- [ ] `cargo tree -p lw-store` shows no `netlink-sys`, `zbus` or `sdjournal`.
- [ ] No golden file changes; Linux behaviour is the same.
- [ ] Owned files: `crates/lw-store/Cargo.toml`, `crates/lw-store/src/retention/sync.rs`

## How to check

Full CI on the CI host. `--no-default-features` passes.

## Dropped

Folded into 0404.
