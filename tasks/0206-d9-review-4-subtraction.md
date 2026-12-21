---
id: 0206
title: D9: review 4 subtraction (redundant speed test, ratchetlib copies, mode argument, stale text)
status: dropped
priority: p3
size: s
depends: 0204
branch:
---

## Why

PARKED (owner, 2026-12-03): no more tooling work in linkwatch; agent-kit (`ak`) will replace the tools.

Opus review 4, subtraction items.

1. Delete `the_hop_lookup_stays_linear_after_a_clock_step_back` (`reclassify.rs`): a HashMap cannot
   become quadratic; the test runs 1M envelopes in debug and leaks a thread on timeout.
2. `size-ratchet.py` uses `ratchetlib.ROOT`, `read_counts`, `write_counts`.
3. One encoding of the test-file rule in `ratchetlib` (`is_test_file` from `TEST_GLOBS`).
4. `check-doc-paths.py` takes no `mode`. `pattern-ratchet.py:271` must not rewrite the text of
   `until_problem`: add a `subject` parameter.
5. Remove the "Fixed in 0186" history from the H6a gap column in `docs/process/rules-map.md`.

Model: Sonnet. Kind: refactor. Every gate gives the same result before and after.

## Done when

- [ ] All items done; full CI passes.

## How to check

`TARGET_VOLUME=lw-target-0206 scripts/ci.sh --docker`.
Files you own: `crates/lw-core/src/analyze/reclassify.rs`, `tools/**`, `docs/process/rules-map.md`, `tasks/0206-*.md`.

## Dropped

Tooling that ak replaces (owner yes, 2026-12-21).
