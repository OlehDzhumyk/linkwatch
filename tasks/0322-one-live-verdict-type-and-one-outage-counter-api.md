---
id: 0322
title: "One LiveVerdict type from monitor to surfaces; split the outage counter (architecture review 2)"
status: todo
priority: p2
size: s
depends: 0321
branch:
---

## Why

Architecture review 2 (`.git/handover/1-0-arch-review-2.md`), should 1-3 and 5 subtraction items.

## Done when

- [ ] `LiveVerdict` in lw-model with `router_not_excluded()` (one path and `provable_by_one_path`);
      `LiveSnapshot.verdict: Option<LiveVerdict>` replaces `verdict` + `one_path` (JSON by adding
      only: keep the old fields in the API); `OverrunHold::verdict` carries it; lw-live lib.rs:141,
      overrun.rs:103 and verdict/one_path.rs:47 call the method; the tuple in tick.rs and the
      hand-built value in report.rs:172 go.
- [ ] `OutageEvidence::tick` split into `end_if_stale(at, gap)` and `add(tick)`; offline calls
      `add` only; the `i64::MAX` gap and the unused `-> bool` go; `GatewayEvidence::add` private.
- [ ] One `classify::has_link(carrier, state)` for classify.rs:155 and ingest.rs:195.
- [ ] No golden change; tests of 0316, 0317, 0318 pass unchanged.

## How to check

`sh scripts/verify-changed.sh`; full CI. Verdict logic: second-family review.
