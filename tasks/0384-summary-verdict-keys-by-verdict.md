---
id: 0384
title: The session summary keys verdict seconds by Verdict and its test helper filters as the live loop
status: done
priority: p1
size: s
depends:
branch: t3/w13-tests-on-base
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

- [x] `verdict_s` is keyed by `Verdict`, filtered with `names_failure()`; strings only in `json()`.
- [x] `record()` applies `takes_part_in_verdict`; the row expects `unknown`; the row fails on the old helper.
- [x] summary.json keys and values unchanged for every golden fixture.

## How to check

Full CI on the CI host.

## Result

- `verdict_s` is a list of `(Verdict, seconds)`: `Verdict` has no order and no hash, and
  `lw-model` was not in the scope. `json()` sorts by name, so the keys and the tie rule stay.
- No golden fixture holds a `summary.json`, so no golden file shows this. The table
  `the_session_list_verdict_from_the_seconds_of_each_verdict` passes on the old and the new
  `summary.rs` (CI host).
- Red on the old `record()` helper: `a Wi-Fi without link takes no part`, left `"single_path"`,
  right `"unknown"`.

## Follow-ups
