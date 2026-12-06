---
id: 0297
title: "Review 7: small fixes and deletions"
status: todo
priority: p3
size: s
depends: 0283, 0288
branch:
---

## Why

Opus review 7 (2026-12-06, range 640fa34..551be19). Each line is one commit. Model: Sonnet.

## Done when

- [ ] `lw-run/src/summary.rs` writes null, not 0.00, availability for an unmeasured session.
- [ ] One linked-in-run helper in `classify` for `ingest.rs` and `summary.rs` (S5).
- [ ] Delete the `LINKWATCH_0192_OUT` debug output in `summary/tests.rs` (S7).
- [ ] `lw-store/src/recover.rs` keeps the temp file on any claim error.
- [ ] `debug_assert!` that `incidents::groups` input is sorted.
- [ ] Lower the baseline of `lw-run/src/lib.rs`; fix the stale doc at `verdict/mod.rs` and "1 more anomalies".
- [ ] `path_tick` allocates less; finished compression handles are pruned.
- [ ] The `_typos.toml` comment names no router vendor.
- [ ] Move `MAX_SAMPLE_INTERVAL_S` (`analyze/ingest.rs`) to `analyze/limits.rs`; add rows for exactly 10 s and 11 s (0288 re-check).
- [ ] Owned files: crates/lw-core/src/**, crates/lw-run/src/**, crates/lw-store/src/**, tools/size-baseline.json, _typos.toml, testdata/golden/**, CHANGELOG.md, tasks/0297-*.md

## How to check

`TARGET_VOLUME=lw-target-0297 sh scripts/verify-changed.sh`, then full CI.
