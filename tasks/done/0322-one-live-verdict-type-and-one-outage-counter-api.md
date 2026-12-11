---
id: 0322
title: "One LiveVerdict type from monitor to surfaces; split the outage counter (architecture review 2)"
status: done
priority: p2
size: s
depends: 0321
branch: t3/task-0322
---

## Why

Architecture review 2 (`.git/handover/1-0-arch-review-2.md`), should 1-3 and 5 subtraction items.

## Done when

- [x] `LiveVerdict` in lw-model with `router_not_excluded()` (one path and `provable_by_one_path`);
      `LiveSnapshot.verdict: Option<LiveVerdict>` replaces `verdict` + `one_path` (JSON by adding
      only: keep the old fields in the API); `OverrunHold::verdict` carries it; lw-live lib.rs:141,
      overrun.rs:103 and verdict/one_path.rs:47 call the method; the tuple in tick.rs and the
      hand-built value in report.rs:172 go.
- [x] `OutageEvidence::tick` split into `end_if_stale(at, gap)` and `add(tick)`; offline calls
      `add` only; the `i64::MAX` gap and the unused `-> bool` go; `GatewayEvidence::add` private.
- [x] One `classify::has_link(carrier, state)` for classify.rs:155 and ingest.rs:195.
- [x] No golden change; tests of 0316, 0317, 0318 pass unchanged.

## How to check

`sh scripts/verify-changed.sh`; full CI. Verdict logic: second-family review.

## Notes (lead, 2026-12-06)

- Tests of 0317 changed only where `LiveSnapshot` lost its `one_path` field (web report test,
  advice tests set `verdict: Some(LiveVerdict { .. })`) and in the `tick_of` harness; every
  assert is the same. `OverrunHold::verdict` stays generic, so its 0317 test is unchanged.
- `has_link` also replaces the third copy in `lw-run/src/summary.rs` (`is_no_link(Ethernet, ..)`).

## Follow-ups

Second-family review (gemini-4-neon, 2026-12-06): safe, confidence high. Nits, not done here:
- No test covers the tick loop when the verdict stays and `one_path` changes (the caveat must
  follow, with no verdict-change event); `overrun.rs` hold test still uses a tuple. -> 0353.
- `Caveat { one_path }` and `outage_msg` rebuild a `LiveVerdict`: pass `LiveVerdict` to
  `OutageAlert` instead. (fixed 2354b8d: task 0325, `outage_msg` and the alert take `LiveVerdict`; `Caveat` is gone.)
- The web test of the one-path caveat could also assert `/api/status` `verdict`. -> 0353.
