---
id: 0184
title: D5: one Sample test builder; delete the hand-written Sample literals (review 2)
status: done
priority: p3
size: m
depends: 0179
branch: t3/task-0184
---

## Why

Opus review 2026-12-02, subtraction. `crates/lw-core/src/analyze/hop.rs:188-209` and
`stages/mod.rs:697-718` are two more hand-written `Sample` literals: there are now 16 in 15 files.
One `Sample` builder in `lw-model` behind a `test-util` feature (or `#[cfg(test)]` in the crate
and a feature for other crates) replaces them. A new field in `Sample` then touches one place.
Start after 0179 (same files). Model: Sonnet. Kind: refactor (no golden change).

## Done when

- [x] The builder exists; the 16 literals use it (count lines deleted); no `allow`. `--no-default-features` and full CI pass; the builder is not in a release build (check `cargo tree -e features`).

Result (2026-12-24): there were 44 literals in 41 test files, not 16. The branch removes 703 lines
and adds 102 in the crates that use the builder. `crates/lw-store/src/compat_tests.rs` keeps its full
literal: there a new field must stop the build. The product literal in `crates/lw-run/src/tick.rs` stays.

## How to check

`TARGET_VOLUME=lw-target-0184 scripts/ci.sh --docker` passes.
Files you own: `crates/lw-model/**`, test modules of `crates/lw-core/**` and `crates/lw-sense/**` and `src/**` that hold a `Sample` literal (list them in the report), `Cargo.toml`, `CHANGELOG.md`, `tasks/0184-*.md`.

## Dropped, then opened again

Code change with no user effect (owner yes, 2026-12-21).

Opened again (owner yes, 2026-12-23): before the collectors, after the pause. Architecture review 15:
one new field in `Sample` changes about 50 files.
