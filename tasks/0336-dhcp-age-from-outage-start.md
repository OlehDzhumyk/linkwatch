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

- [x] The age is measured from the outage start: the earliest start of the episodes still open
      at `r.to`, computed in lw-core (`verdict::Basis`), so it survives restarts.
- [x] A row fails on master: change at outage start - 30 s, verdict kind flips at +700 s ->
      `dhcp_server_changed`. A restart row too.
- [x] One shared const for the security event time format, used by
      `analyze/stages/context.rs` and `verdict/dhcp_age.rs` (f3).
- [x] Wrap the long doc line in `crates/lw-core/src/verdict/mod.rs` (f4, nit).

## How to check

`TARGET_VOLUME=lw-target-0336 sh scripts/verify-changed.sh`, then full CI.
