---
id: 0183
title: D4: delete dead text and code in format-rs.sh and the guard.sh header (review 2)
status: dropped
priority: p3
size: xs
depends: 0181, 0182
branch:
---

## Why

PARKED (owner, 2026-12-03): no more tooling work in linkwatch; agent-kit (`ak`) will replace the tools.

Opus review 2026-12-02, subtraction. (1) `.claude/hooks/format-rs.sh:9-40`: the python walk that reads
the edition from `Cargo.toml`. A one-line `edition = "2024"` in `rustfmt.toml` does the same and
rustfmt already reads that file (check that the repo `rustfmt.toml` accepts the key and that
`cargo fmt --check` stays green). (2) `.claude/hooks/guard.sh:4-12`: the rule list repeats the
`guard_git.py` docstring and rules-map row H5: name `guard_git.py` instead. Model: Sonnet.
Kind: refactor of hooks (no behaviour change; the format hook test rows keep passing: adapt only the
row that asserted the Cargo walk).

## Done when

- [ ] Lines deleted are counted in the report. `guard.test.sh` passes. Full CI passes.

## How to check

`TARGET_VOLUME=lw-target-0183 scripts/ci.sh --docker` passes.
Files you own: `.claude/hooks/format-rs.sh`, `.claude/hooks/guard.sh` (header), `.claude/hooks/guard.test.sh` (format rows), `rustfmt.toml`, `CHANGELOG.md`, `tasks/0183-*.md`.

## Dropped

guard.sh is gone (41181341). The format-rs.sh edition walk from Cargo.toml moved to task 0516 (C1).
