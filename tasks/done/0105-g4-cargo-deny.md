---
id: 0105
title: G4: cargo-deny replaces cargo-audit
status: done
priority: p2
size: s
depends: 
branch: t3/ci-gates-fmt-guard-deny
---

## Why

cargo-deny checks advisories and also bans crates and sources. The project must not use OpenSSL (pure Rust, small image).

## Done when

- [x] `deny.toml` bans `openssl` and unknown sources and keeps the advisory check.
- [x] `cargo-audit` is removed from CI and scripts.
- [x] CI runs `cargo deny check`.

## How to check

`cargo deny check` exits 0 on master. Adding an `openssl` dependency in a scratch branch makes it fail.
