---
id: 0318
title: "1.0 C1: one outage-evidence counter for the live classifier and the analyzer"
status: todo
priority: p1
size: s
depends: 0300
branch:
---

## Why

Architecture review of the 0300 range (2026-12-06, should, CONFIRMED). The gap reset and the
own-activity filter are written twice (classify.rs:165-176, episodes.rs:98-118), and the two sides
differ on ticks without link: live counts wired `LinkDown`/`NoIp` as bad ticks without an answer
and lets them refresh `last_bad`; offline leaves them out (ingest.rs:200-209). Example, wired only:
100 s `WanDown`, 10 s `LinkDown`, a 2 s gap, 100 s `WanDown` with answers: live `SinglePath`,
offline `InternetProblem`. Do this together with 0316 (minimum non-own ticks): same counter.

## Done when

- [ ] One `OutageEvidence::tick(now, gap, state, answered, own)` in `classify/evidence.rs`, used by
      both sides; it skips no-link ticks on both sides.
- [ ] The example above gives the same cause live and offline (table test in
      `analyze/tests/one_path_evidence.rs`); it fails on the current code.
- [ ] ADR 0010 updated; the "no-link tick difference" follow-up in task 0300 is closed.
- [ ] Second-family review (verdict logic).

## How to check

`sh scripts/verify-changed.sh` in Docker; each new test fails on the code before the fix (mutation).
