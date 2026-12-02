---
id: 0167
title: Q6: drop the ratchet rules unwrap, unsafe, allow where a lint already enforces them
status: blocked
priority: p2
size: s
depends: 
branch:
---

## Why

Opus review 2026-12-02, subtraction. Three of the four rules of `tools/pattern-ratchet.py` (task
0157, owner rules of 2026-12-02) duplicate a compiler or clippy check: `unwrap` -
`unwrap_used = "deny"` in `Cargo.toml` (its 14 baseline hits are test-only code the tool
wrongly scopes, e.g. `src/web/demo.rs`); `unsafe` - `#![forbid(unsafe_code)]` in all crate roots
(baseline 0); `allow` - clippy `allow_attributes_without_reason = "deny"` exists, but plain
`allow_attributes` is not on, so the 8 `allow`s pass. A duplicate rule gives false counts and a
second place to maintain. This reverses part of the owner's 0157 spec, so it is `blocked` until the
owner answers (HANDOFF "Needs owner"). Model: Sonnet. Kind: tooling.

## Done when

- [ ] Owner decision recorded (which rules go).
- [ ] The chosen rules are removed from the script, its tests and the baseline; for `allow`: the 8 `allow`s become `#[expect(..., reason = "...")]` and clippy `allow_attributes` is denied, or the rule stays.
- [ ] Lines deleted are counted in the report; `unsafe_code = "forbid"` is a workspace lint (one place). Full CI passes.

## How to check

`TARGET_VOLUME=lw-target-0167 scripts/ci.sh --docker` passes.
