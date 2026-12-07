---
id: 0340
title: "Late ticks (host stall) do not feed the loss window or DNS memory of PathClassifier"
status: todo
priority: p1
size: s
depends: 0339
branch:
---

## Why

Review of 0339 (Opus r1 f4; worker item 4). Two late ticks with partial loss in one 30-tick
window cross `degraded_loss_pct` (2/30 x 0.5 = 3.3 % > 2 %). The path then stays `degraded` for
about 29 on-time ticks. The analyzer counts those on-time ticks; several stalls closer than one
window give a degraded finding of at least `DEGRADED_MIN_S` against the network for a host fault.
Gemini r1 f1 of 0339: `DnsMemory::record` (classify/dns.rs:27) gets `own` without `s.overrun`, so
two stalled DNS ticks make healthy on-time ticks `DnsDown`: live `Verdict::Dns` without
`host_stalled`, an urgent `outage:dns` alert on Light, a network `DnsDown` episode offline.
This breaks the observer rule. It exists on master; 0339 had no behaviour change in scope.
Not in scope: skipping overrun in `debounce()` (it would hide an outage when every tick is late).

## Done when

- [ ] `PathClassifier::feed` (crates/lw-core/src/classify.rs) does not count an overrun tick in
      the loss window (proposal: `counted = base == Ok && !own && !s.overrun`); live loop, full
      load and `--reclassify` agree (A4 agreement test stays green).
- [ ] `DnsMemory::record` does not count an overrun tick as a DNS failure (`d.ok || (!own && !s.overrun)`);
      check `OutageEvidence` treats overrun like own (`own || s.overrun`). A row each, failing on
      the old code.
- [ ] Own traffic (ANALYSIS-MAP D5): the classifier skips own-traffic ticks in the loss window as
      the analyzer does for Degraded runs (`analyze/ingest.rs`), or this file records why not; a row
      if it changes.
- [ ] A row: the 0339 item 4 input gives no `degraded` state on the late case and `degraded` with
      the same partial ticks on time; it fails on the old code.
- [ ] Golden diff: none expected; each entry explained if any (golden-diff-explainer).
- [ ] Second-family review (observer rule).
- [ ] 0333 Decisions: the "its own task" line names 0340.

## How to check

`TARGET_VOLUME=lw-target-0340 sh scripts/verify-changed.sh`, then full CI; the new rows fail on the old code (Rejects).

## Follow-ups
