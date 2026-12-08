---
id: 0384
title: The session summary keys verdict seconds by Verdict and its test helper filters as the live loop
status: todo
priority: p1
size: s
depends:
branch:
---

## Why

Architecture review 12 f1, f2 (`.git/handover/1-0-arch-review-12.md`).
- f1: `crates/lw-run/src/summary.rs:89` filters `k != "all_ok" && k != "unknown"` on string keys, and the
  fallback at `:92` adds a second string rule. That is `Verdict::names_failure` again (0381: "the one
  place of this rule").
- f2: the test helper `record()` (`crates/lw-run/src/summary/tests.rs:92`) calls `classify::verdict` on all
  states and skips `takes_part_in_verdict` (production: `tick.rs:44`). Row "a Wi-Fi without link fails"
  (`:204`) expects `single_path`; the product writes `unknown` and the report says `nothing_measured`.

Kind: refactor plus a test fix (no golden change). Model: Sonnet.

## Done when

- [ ] `verdict_s` is keyed by `Verdict`, filtered with `names_failure()`; strings only in `json()`.
- [ ] `record()` applies `takes_part_in_verdict`; the row expects `unknown`; the row fails on the old helper.
- [ ] summary.json keys and values unchanged for every golden fixture.

## How to check

Full CI on the CI host.
