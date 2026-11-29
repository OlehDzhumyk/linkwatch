---
id: 0102
title: G1: formatting check in CI
status: done
priority: p1
size: xs
depends: 
branch: t3/ci-gates-fmt-guard-deny
---

## Why

Formatting drift makes noisy diffs. CI does not check it.

## Done when

- [x] `cargo fmt --check` runs in `scripts/ci.sh` and in GitHub CI.
- [x] The tree is formatted once, in its own commit.

## How to check

Run `cargo fmt --check` in Docker; it exits 0.
