---
id: 0318
title: "1.0 C1: one outage-evidence counter for the live classifier and the analyzer"
status: done
priority: p1
size: s
depends: 0300
branch: t3/task-0318-0316
---

## Why

Architecture review of the 0300 range (2026-12-06, should, CONFIRMED). The gap reset and the
own-activity filter are written twice (classify.rs:165-176, episodes.rs:98-118), and the two sides
differ on ticks without link: live counts wired `LinkDown`/`NoIp` as bad ticks without an answer
and lets them refresh `last_bad`; offline leaves them out (ingest.rs:200-209). Example, wired only:
100 s `WanDown`, 10 s `LinkDown`, a 2 s gap, 100 s `WanDown` with answers: live `SinglePath`,
offline `InternetProblem`. Do this together with 0316 (minimum non-own ticks): same counter.

## Done when

- [x] One `OutageEvidence::tick(now, gap, state, answered, own)` in `classify/evidence.rs`, used by
      both sides; it skips no-link ticks on both sides.
- [x] The example above gives the same cause live and offline (table test in
      `analyze/tests/one_path_evidence.rs`); it fails on the current code.
- [x] ADR 0010 updated; the "no-link tick difference" follow-up in task 0300 is closed.
- [x] Second-family review (verdict logic): two rounds, see task 0316.

## How to check

`sh scripts/verify-changed.sh` in Docker; each new test fails on the code before the fix (mutation).

## Result

- `classify::OutageEvidence::tick(EvidenceTick, gap_s)` (one struct argument instead of five
  arguments). `PathClassifier` and `OpenEp` both hold one. Live tracks "linked in this run" as
  the analyzer does, so a Wi-Fi that never associated is no outage either.
- The test uses 30 s without link instead of 10 s: with 10 s the old live share is 200 of 210,
  above 95 %, so the old code gave the same answer.
- The live skip of a Wi-Fi before its first link is tested
  (`a_wifi_before_its_first_link_is_no_outage_live_or_offline`): a Wi-Fi that associates into
  an outage takes part, so the ticks before its link must not dilute the evidence.
- Mutation: live without the first-link rule fails that test.
- Mutation: live without the no-link skip fails the new test.
