---
id: 0212
title: D10: review 5 subtraction in product code (one ScanTail per path, OwnTicks, small deletions)
status: todo
priority: p3
size: s
depends: 0124
branch:
---

## Why

Opus review 5.

(Items 1-3 moved to S1, task 0124. Done in task 0213: the classifier keeps the DNS memory and the
one scan tail, `OwnTicks`, `scan_or_tail` deleted. Open here: items 4 and 5.)

1. `classify/dns.rs`: `DnsMemory` keeps its own `ScanTail`; compute `OwnActivity` once per tick and
   pass it to `dns.record` and `PathClassifier::feed` (live loop and reclassify).
2. Delete `OwnActivity::scan_or_tail` (only `any()` calls it).
3. One `OwnTicks` struct instead of the scan, tail and speed-test counters copied through `OpenEp`,
   `EpFlags` and `IncidentFacts`.
4. `analyze/ingest.rs`: `max(0.2)` should use `attribution::limits::MIN_TICK_S`.
5. `crates/lw-run/src/tick/hop.rs` DNS tail test: assert the expected state and add a control row.

Model: Sonnet. Kind: refactor; no golden change. A shared test `Sample` builder is task 0184.

## Done when

- [ ] All items done; full CI passes with no golden change.

## How to check

`TARGET_VOLUME=lw-target-0212 scripts/ci.sh --docker`.
Files you own: `crates/lw-core/src/**`, `crates/lw-run/src/**`, `tasks/0212-*.md`.
