---
id: 0297
title: "Review 7: small fixes and deletions"
status: dropped
priority: p3
size: s
depends:
branch:
---

## Why

Opus review 7 (2026-12-06, range 640fa34..551be19). Each line is one commit. Model: Sonnet.

## Done when

- [x] `lw-run/src/summary.rs` writes null, not 0.00, availability for an unmeasured session.
      Evidence (0595): `availability_pct` is `Option` (`crates/lw-run/src/summary.rs:70`); test in `summary/tests.rs:293`.
- [x] One linked-in-run helper in `classify` for `ingest.rs` and `summary.rs` (S5).
      Evidence (0595): `has_link` in `classify`, used by `analyze/ingest.rs:278` and `availability.rs:34`.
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

## Dropped

Split (triage 0595, 2026-12-22). Outcome of each open box on b841f044:
- `LINKWATCH_0192_OUT`: still there; filed as 0598.
- `recover.rs` temp file: still there; filed as 0598.
- `debug_assert!` for `incidents::groups`; rows for 10 s and 11 s; "1 more anomalies": filed as 0599.
- `MAX_SAMPLE_INTERVAL_S` moved: done (`crates/lw-core/src/analyze/limits.rs:53`).
- Baseline of `lw-run/src/lib.rs`: done, the file has no baseline row.
- "Stale doc at `verdict/mod.rs`": dropped. The task does not say which line. The module doc names the vote of task 0496, so it was rewritten after this review.
- Pruned compression handles: done (`crates/lw-store/src/writer.rs`, `retain(|h| !h.is_finished())`). `path_tick` allocation: filed as 0601.
- `_typos.toml` names a router vendor: filed as 0274.
