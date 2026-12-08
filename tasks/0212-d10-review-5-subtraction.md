---
id: 0212
title: D10: review 5 subtraction in product code (one ScanTail per path, OwnTicks, small deletions)
status: blocked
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

- [ ] All items done; full CI passes with no golden change.

## How to check

`TARGET_VOLUME=lw-target-0212 scripts/ci.sh --docker`.
Files you own: `crates/lw-core/src/**`, `crates/lw-run/src/**`, `tasks/0212-*.md`.

## Result

- Item 5 done. `a_dns_query_lost_in_the_scan_tail_does_not_count` asserts `Ok` and has the
  control row without a scan. Mutations in `classify.rs` (CI host):
  `discounted(own, late)` -> `discounted(false, late)` fails `scan` (left `DnsDown`, right `Ok`);
  -> `discounted(true, late)` fails `control: no scan` (left `Ok`, right `DnsDown`).

## Follow-ups

- Item 4 is open. `attribution::limits` is a private module (`mod limits;` in
  `crates/lw-core/src/analyze/attribution.rs`), so `ingest/record.rs` and
  `stages/iface_report.rs` cannot name `MIN_TICK_S`. `attribution.rs` was not in the files of the
  brief. Fix: `pub(super) mod limits;` there, then use `limits::MIN_TICK_S` in `is_heavy`
  (`record.rs`) and in `airtime_congestion_stalls` (`iface_report.rs`): both take a rate over a
  tick with the same floor of 0.2 s.
