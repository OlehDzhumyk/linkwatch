---
id: 0362
title: "An outage whose layer changes every few seconds still sends its alert"
status: doing
priority: p2
size: s
depends: 0343, 0365
branch: t3/w7-alerts
---

## Why

0343 design Q2 (owner 2026-12-07: a follow-up, not 0343). `OutageAlert` measures from the start of
the current verdict. An outage whose layer changes every few seconds can stay under
`min_outage_s` for each verdict and send no alert. The hold does not cause it.

## Done when

- [x] Decide (Opus): the alert time counts from the start of the bad run across layer changes, or
      a written reason why not. Record it here. (Decision below.)
- [x] A `stall_tests` row: bad verdicts that alternate layers for longer than `min_outage_s` send one
      alert; it fails on master. (`stall_tests::table::r30_...`.)
- [ ] Second-family review (alerts and observer rule).

## Decision (Opus, 2026-12-07)

Yes: the alert time counts from the start of the bad run (`VerdictTrack::bad_since`: the first tick
of a run of failing verdicts; a verdict that is not failing, `AllOk` or `Unknown`, ends the run).
`OverrunHold::outage_since` still takes the later of that start and the time the stall mark
cleared (task 0343 Q1). Reasons: (1) an outage is a fact of the connection, not of one layer; a
layer change inside it is no recovery; (2) the open alert already covers the whole run (no second
alert on a layer change, no recovery until `AllOk`), so its start must too. Not changed: the alert
key names the layer of the tick that sends it; `verdict_since` of the live view and the
`verdict_change` event still start at each layer change.

Rows: R30 (new): `[DEAD x4, UP_DEAD x4] x5`, each layer 4 s: u `outage:router_problem` @12; master:
no alert. R6 (changed, same defect): u `outage:upstream_problem` @19 -> @12 (the run starts at 2,
the layer change at 9). No other `stall_tests::table` row changes.

## How to check

Full CI; `verify-changed.sh` alone (task 0360).
