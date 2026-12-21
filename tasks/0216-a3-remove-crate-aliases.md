---
id: 0216
title: A3: remove the `use lw_x as x` crate aliases left by the move (mechanical rename)
status: dropped
priority: p3
size: m
depends: 0208, 0209, 0211
branch:
---

## Why

Task 0213 kept aliases such as `use lw_model as model` and `extern crate self as session` in about 9
crate roots, so the moved code compiled unchanged. Now there are two names for one crate. Rename
every use to the crate name and delete the aliases (about 300 lines). Decided by the coordinator for
the owner, 2026-12-03: after the bug tasks, because it touches most files.

Model: Sonnet. Kind: mechanical refactor; no behaviour or golden change.

## Done when

- [ ] No alias left (`grep` shown). Full CI passes; no golden change.

## How to check

`TARGET_VOLUME=lw-target-0216 scripts/ci.sh --docker`.
Files you own: `crates/**`, `src/**`, `tasks/0216-*.md`.

## Dropped

Code change with no user effect (owner yes, 2026-12-21).
