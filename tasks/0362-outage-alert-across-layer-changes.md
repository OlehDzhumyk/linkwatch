---
id: 0362
title: "An outage whose layer changes every few seconds still sends its alert"
status: todo
priority: p2
size: s
depends: 0343, 0365
branch:
---

## Why

0343 design Q2 (owner 2026-12-07: a follow-up, not 0343). `OutageAlert` measures from the start of
the current verdict. An outage whose layer changes every few seconds can stay under
`min_outage_s` for each verdict and send no alert. The hold does not cause it.

## Done when

- [ ] Decide (Opus): the alert time counts from the start of the bad run across layer changes, or
      a written reason why not. Record it here.
- [ ] A `stall_tests` row: bad verdicts that alternate layers for longer than `min_outage_s` send one
      alert; it fails on master.
- [ ] Second-family review (alerts and observer rule).

## How to check

Full CI; `verify-changed.sh` alone (task 0360).
