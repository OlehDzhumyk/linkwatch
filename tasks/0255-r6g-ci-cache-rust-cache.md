---
id: 0255
title: R6g: CI cache steps through rust-cache instead of prune.py and four copied step pairs (review 6 subtraction)
status: dropped
priority: p3
size: xs
depends:
branch:
---

## Why

Opus review 6, architecture subtraction. `ops/ci-cache/prune.py` (105 lines) and the restore/save step
pairs copied in two jobs (`.github/workflows/ci.yml:48-65`, `158-175`). `Swatinem/rust-cache` with
`save-if` on master gives the rustc + Cargo.lock key, the removal of workspace crates and incremental
data, and the registry prune. It does not give the size cap or the purge: keep only the `cache-purge`
job if the cap is still needed. Compare run times and cache sizes with the 0214 numbers (task file).

Model: Sonnet. Kind: CI (subtraction).

## Done when

- [ ] Times and cache sizes are equal or better than 0214's; actionlint and zizmor pass; `prune.py` is gone or the reason is written.

## How to check

`TARGET_VOLUME=lw-target-0255 scripts/ci.sh --docker`.
Files you own: `.github/workflows/ci.yml`, `ops/**`, `docs/ops/**`, `tasks/0255-*.md`.

## Dropped

Tooling that ak replaces (owner yes, 2026-12-21).
