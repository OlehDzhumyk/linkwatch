---
id: 0105
title: G4: cargo-deny replaces cargo-audit
status: todo
priority: p2
size: s
depends: 
branch: 
---

## Why

cargo-deny checks advisories and also bans crates and sources. The project must not use OpenSSL (pure Rust, small image).

## Done when

- [ ] `deny.toml` bans `openssl` and unknown sources and keeps the advisory check.
- [ ] `cargo-audit` is removed from CI and scripts.
- [ ] CI runs `cargo deny check`.

## How to check

`cargo deny check` exits 0 on master. Adding an `openssl` dependency in a scratch branch makes it fail.
