---
id: 0315
title: "1.0 R6: a CI gate that the core build has no rustls-rustcrypto"
status: done
priority: p1
size: xs
depends:
branch: t3/1-0-core-tree-gate
---

## Why

docs/RELEASE-1.0.md R6 and ARCHITECTURE §3.5: the core build (`--no-default-features`) has no
TLS stack. It passes today; nothing kept it so.

## Done when

- [x] `scripts/ci.sh` and `.github/workflows/ci.yml` fail when
      `cargo tree --locked --no-default-features -e normal --target all -i rustls-rustcrypto`
      finds the crate, and on any other cargo error (fails closed).

## Result

Review 2026-12-06 (Opus, level 1): no must or should; the gate is strictly stricter. Nit kept for
later: the pass depends on the cargo text "did not match any packages" (a change gives a false
failure, never a false pass).

## How to check

`sh scripts/ci.sh` (the core-tree step) and the GitHub CI job; a mutant that adds the crate to the core build fails it.
