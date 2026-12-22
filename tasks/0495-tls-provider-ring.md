---
id: 0495
title: "lw-tls: change the TLS provider from rustls-rustcrypto to ring (after 1.0)"
status: blocked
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
- [ ] Each release target builds (musl, aarch64, the others of the release workflow).
- [ ] The `core-tree` gate still passes; the docs line on the pre-release risk is removed or changed.

## How to check

`FULL=1 ak ci remote` GREEN; the release build of each target passes; `cargo tree -i rustls-rustcrypto` finds no hit.

## Blocked (2026-12-22)

The musl builds of `ci.yml` (job `static`) and `release.yml` fail with `ring` until the workflows set
`CC_x86_64_unknown_linux_musl=gcc` and `CC_aarch64_unknown_linux_musl=clang` (ADR 0019, Update). With
these settings both targets build. The workflows, `scripts/ci.sh` and `.agent-kit.toml` are owner
files: the coordinator has the patch. The gate `core-tree` still looks for `rustls-rustcrypto`, which
no build can have now; the patch makes it look for `ring`. Do not merge this branch without the patch.
