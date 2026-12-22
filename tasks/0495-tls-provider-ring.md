---
id: 0495
title: "lw-tls: change the TLS provider from rustls-rustcrypto to ring (after 1.0)"
status: done
priority: p3
size: s
depends: 0133
branch: t3/task-0495
---

## Why

ADR 0019 (docs/adr/0019-tls-provider-pre-release-until-after-1-0.md): the TLS provider of the `cve`
and `alerts` features is a pre-release that is not audited. After 1.0 change it to `ring`.
Kind: dependency change. Model: Sonnet.

## Done when

- [x] `crates/lw-tls` uses the `ring` provider; `rustls-rustcrypto` is gone from Cargo.toml and Cargo.lock, or kept only for a target that cannot build `ring` (named in ADR 0019).
- [x] Each release target builds (musl, aarch64, the others of the release workflow). Note: with the C compiler settings in `ci.yml` and `release.yml` (ADR 0019, Update item 3).
- [x] The `core-tree` gate still passes; the docs line on the pre-release risk is removed or changed. Note: the gate looks for `ring` now.

## How to check

`FULL=1 ak ci remote` GREEN; the release build of each target passes; `cargo tree -i rustls-rustcrypto` finds no hit.
