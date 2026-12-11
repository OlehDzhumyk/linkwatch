---
id: 0167
title: Q6: drop the ratchet rules unwrap and unsafe; keep allow and add clippy allow_attributes
status: done
priority: p2
size: s
depends: 
branch: t3/drop-ratchet-rules-allow-attributes
---

## Why

Opus review 2026-12-02, subtraction. Three of the four rules of `tools/pattern-ratchet.py` (task
0157, owner rules of 2026-12-02) duplicate a compiler or clippy check: `unwrap` -
`unwrap_used = "deny"` in `Cargo.toml` (its 14 baseline hits are test-only code the tool
wrongly scopes, e.g. `src/web/demo.rs`); `unsafe` - `#![forbid(unsafe_code)]` in all crate roots
(baseline 0); `allow` - clippy `allow_attributes_without_reason = "deny"` exists, but plain
`allow_attributes` is not on, so the 8 `allow`s pass. A duplicate rule gives false counts and a
second place to maintain. Model: Sonnet. Kind: tooling.

## Owner decision (2026-12-02)

Drop the `unwrap` and `unsafe` rules (clippy `unwrap_used = "deny"` and `forbid(unsafe_code)`
enforce them). Keep the `allow` rule, and add clippy `allow_attributes = "deny"`. The task is
unblocked.

## Done when

- [x] The `unwrap` and `unsafe` rules are removed from `tools/pattern-ratchet.py`, its tests, `tools/pattern-baseline.json`, and the CI and rules-map text that name them (count the deleted lines in the report).
- [x] `unsafe_code = "forbid"` is one workspace lint (not repeated in each crate root), if the crate roots can drop theirs without a build error; if not, say why in the report.
- [x] `allow_attributes = "deny"` is on (workspace lints). The 8 `allow`s become `#[expect(..., reason = "...")]`, or are removed when the lint they silence no longer fires. The `allow` rule stays in the ratchet only for `cfg_attr` forms the lint cannot see; if none exist, say so and propose its removal in the report (do not remove it in this task).
- [x] `Baseline-change:` is not needed (the baseline only shrinks). Full CI passes, also `--no-default-features`.

## How to check

`TARGET_VOLUME=lw-target-0167 scripts/ci.sh --docker` passes.
Files you own: `tools/pattern-ratchet.py`, `tools/test_pattern_ratchet.py`, `tools/pattern-baseline.json`, `Cargo.toml` (lints), `crates/*/src/lib.rs` and `src/main.rs` (the `forbid` line only), the files that hold the 8 `allow`s, `docs/process/rules-map.md` (rows of these rules), `CHANGELOG.md`, `tasks/done/0167-*.md`.
