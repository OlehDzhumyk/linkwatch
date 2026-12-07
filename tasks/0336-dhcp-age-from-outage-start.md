---
id: 0336
title: "Live DHCP headline: measure the change age from the outage start, not the verdict kind start"
status: done
priority: p1
size: s
depends: 0291
branch: t3/task-0336
---

## Why

Review of 0291 (Opus, round 2, f2, f3, f4). The live headline yields the DHCP server change to
the layer sentence when the change is older than `DHCP_CHANGE_OLD_S` (600 s) before
`LiveSnapshot::verdict_since`. But `verdict_since` (`crates/lw-run/src/tick.rs`) resets on every
verdict kind change (LineProblem -> IspProblem, a short SinglePath flip) and on a monitor
restart. During a rogue-router outage longer than 600 s such a reset makes the change look old,
and the headline blames the line: false network blame.

## Done when

- [x] The age is measured from the outage start, computed in lw-core (`Report.outage_start`, set
      by the analyzer), so it survives verdict kind changes, restarts, stops and host freezes.
- [x] A row fails on master: change at outage start - 30 s, verdict kind flips at +700 s ->
      `dhcp_server_changed`. A restart row too.
- [x] ~~One shared const for the security event time format (f3).~~ Replaced by the lead: the
      typed `Report.last_dhcp_server_change`; no event time is read back from text, so no const.
- [x] Wrap the long doc line in `crates/lw-core/src/verdict/mod.rs` (f4, nit).

## Decisions

- Lead (architecture review 5, f1): the DHCP change time is a typed report field,
  `Report.last_dhcp_server_change` (serde default, left out when none). The stage `context` sets
  it. The detail text "DHCP server changed" of the frozen `lw-security` detector is the only
  signal that tells a DHCP change from a gateway change, so the match stays, once, at the event.
  `Report` has no ts binding, so no binding changes.
- The support pack keeps `is_gateway_or_dhcp_change` (detector id `rogue_gateway`) for its
  rogue-DHCP ask: that ask also covers a gateway change and a second DHCP server.
- Lead (review round 1): the analyzer computes the outage start (`OpenEp`, stage `episodes`). A
  path's outage starts at its first bad tick after a tick with link that is not bad. A hole
  without ticks (a restart of any gap, a graceful stop, a host freeze) closes an episode but not
  the outage; no gap event is needed. `Report.outage_start` is the earliest outage start of the
  paths whose episode is open at the end of the data. It is `#[serde(skip)]`: it describes the end
  of the data, only the live headline reads it, and so the JSON and the golden files stay the
  same. A wrong link can only move the start earlier, which keeps the DHCP headline.
- The plumbing needs one line in `analyze/engine.rs` (the stage order); no other worker edits it.
- f2: `Counts` keeps one value, `dhcp_change_lead_s`. `live` stays a bool: the lead comes from the
  report, not from the live input.
- Known limit: the outage start needs an episode that is open at the end of the report. A live
  outage newer than the cached report (up to 1 min) has none, so the DHCP headline stays.

## How to check

`TARGET_VOLUME=lw-target-0336 sh scripts/verify-changed.sh`, then full CI.
