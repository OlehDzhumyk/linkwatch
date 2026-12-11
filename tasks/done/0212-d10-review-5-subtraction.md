---
id: 0212
title: D10: review 5 subtraction in product code (one ScanTail per path, OwnTicks, small deletions)
status: done
priority: p3
size: s
depends: 0124
branch: t3/w12-tests-on-base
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

- [x] All items done; full CI passes with no golden change.

## How to check

`TARGET_VOLUME=lw-target-0212 scripts/ci.sh --docker`.
Files you own: `crates/lw-core/src/**`, `crates/lw-run/src/**`, `tasks/done/0212-*.md`.

## Result

- Item 5 done. `a_dns_query_lost_in_the_scan_tail_does_not_count` asserts `Ok` and has the
  control row without a scan. Mutations in `classify.rs` (CI host):
  `discounted(own, late)` -> `discounted(false, late)` fails `scan` (left `DnsDown`, right `Ok`);
  -> `discounted(true, late)` fails `control: no scan` (left `Ok`, right `DnsDown`).
- Item 4 done. `is_heavy` (`ingest/record.rs`) and `airtime_congestion_stalls`
  (`stages/iface_report.rs`) use `attribution::limits::MIN_TICK_S` (0.2 s, the same value);
  the module is now `pub(super)`. A refactor: no new row, no golden change.
