---
id: 0184
title: D5: one Sample test builder; delete the hand-written Sample literals (review 2)
status: dropped
priority: p3
size: m
depends: 0179
branch:
---

## Why

Opus review 2026-12-02, subtraction. `crates/lw-core/src/analyze/hop.rs:188-209` and
`stages/mod.rs:697-718` are two more hand-written `Sample` literals: there are now 16 in 15 files.
One `Sample` builder in `lw-model` behind a `test-util` feature (or `#[cfg(test)]` in the crate
and a feature for other crates) replaces them. A new field in `Sample` then touches one place.
Start after 0179 (same files). Model: Sonnet. Kind: refactor (no golden change).

## Done when

- [ ] The builder exists; the 16 literals use it (count lines deleted); no `allow`. `--no-default-features` and full CI pass; the builder is not in a release build (check `cargo tree -e features`).

## How to check

`TARGET_VOLUME=lw-target-0184 scripts/ci.sh --docker` passes.
Files you own: `crates/lw-model/**`, test modules of `crates/lw-core/**` and `crates/lw-sense/**` and `src/**` that hold a `Sample` literal (list them in the report), `Cargo.toml`, `CHANGELOG.md`, `tasks/0184-*.md`.

## Dropped

Code change with no user effect (owner yes, 2026-12-21).

Proposal of the coordinator, 2026-12-23, not approved: open it again before the collectors. Architecture review 15:
one new field in `Sample` changes about 50 files. The question is in HANDOFF.md, section 4.
