---
id: 0145
title: L10: small items of the review of 893adbd..f7b6fa5
status: done
priority: p3
size: s
depends: 
branch: t3/review-nits-dead-code
---

## Why

Dead code, a duplicate order rule and a doc that promises more than the code does.

Files: `crates/lw-sense/src/probe/dns.rs`, `src/web/mod.rs`, `src/web/tests.rs`,
`src/analyze/attribution/facts.rs`, `src/web/api/report.rs`, `src/session/cap.rs`.

## Done when

- [x] `probe/dns.rs::query` (no caller) is deleted; `web/mod.rs::serve` (only a test calls it)
      is deleted or `#[cfg(test)]`; `attribution/facts.rs:55` (`allow(dead_code)` "for future
      callers") is deleted or test-only.
- [x] `web/api/report.rs::report_episodes` takes `rep.episodes.iter().rev()`: the list is already
      in `Episode::time_order` (`stages::episodes::finalize`). A test pins that the report list is
      in `time_order` so the reverse stays correct.
- [x] `session/cap.rs::count_days` and the module doc agree. Today a line with a valid `seq` but
      an envelope the reader rejects (unknown `type`, wrong field type) is counted, and a `.gz`
      line like that raises the dedupe max. Either count only lines whose `type` the reader
      knows, or change the doc to "an upper bound" and say what the cap then does (it may drop a
      few more old lines than needed).

## How to check

`TARGET_VOLUME=lw-target-<task> scripts/ci.sh --docker` passes. No golden file changes.
