---
id: 0316
title: "1.0 C1: one-path gateway evidence counts only with enough ticks that are not our own activity"
status: done
priority: p1
size: s
depends: 0300
branch: t3/task-0318-0316
---

## Why

Second-family review of 0300, round 2 (Gemini Neon, 2026-12-06), finding "should". The offline
analyzer leaves our own ticks (speed test, scan, scan tail) out of `GatewayEvidence`. When nearly
all of an episode is our own activity, the evidence can rest on one tick:

- One Wi-Fi path at -78 dBm. A 45 s speed test: 10 `LanDown` (no gateway answer) and 35 `WanDown`
  (answer). Then 1 `WanDown` tick with an answer that is not our own.
- The episode is 46 s. The speed test explains only `SPEEDTEST_MAX_S` = 30 s (65 % < 80 %), so it
  is `HostAndNetwork`, network-caused.
- Evidence is {1 bad tick, 1 answered} = 100 %. The cause becomes `InternetProblem`, and
  `beyond_router_proven` removes the weak-signal masking.
- Live stays `AllOk` (1 tick is less than `debounce_ticks`).

The same happens with a 15 s scan and its tail plus 1 tick (`SCAN_MAX_S` = 12 s, 75 % < 80 %).
This blames the provider from one tick: against the 1.0 rule "never blame the network falsely".

## Done when

- [x] The episode evidence names a layer beyond the router only when it has at least
      `debounce_ticks` bad ticks that are not our own activity; with fewer, the cause is
      `SinglePath` and masking stays.
- [x] The live rule and the offline rule stay one rule (ADR 0010): the same limit on both sides,
      or a written reason why live already meets it.
- [x] A table test in `crates/lw-core/src/analyze/tests/one_path_evidence.rs` with the two
      examples above (speed test, scan) gives `SinglePath` offline and live. It fails on the
      code at 1704908.
- [x] The round-2 nit of 0300 (a 5 s scan and a 3 s tail as `LanDown`, then 22 `WanDown` with an
      answer: live `InternetProblem`, offline `SinglePath`) is decided: the same answer on both
      sides, or a written reason in ADR 0010.
- [x] A second-family review (verdict logic, owner rule).

## How to check

`sh scripts/verify-changed.sh` in Docker. Mutation: remove the limit; the new table test fails.

## Result

- The minimum is `max(Classify::debounce_ticks, MIN_GATEWAY_EVIDENCE_TICKS)` (3), in
  `GatewayEvidence::proves_router_reached`, so live and offline read one rule. The analyzer
  takes the debounce of the session (`Opts::debounce_ticks` from `reclassify::classify_cfg`).
- Second-family review round 1 (Gemini Neon, not safe, confidence high): F1 must (our own ticks
  could make an offline episode `isp_down` and give a line verdict) fixed by
  `GatewayEvidence::own_named_state`; F2 must (a fixed 3 ignored a debounce above 3) fixed by
  the maximum; F5 tests added (2-tick boundary, Line blinded, Wi-Fi before its first link,
  debounce 6). F1 part (b), debounce against the merge gap: no proof gap, reason in ADR 0010.
- Second-family review round 2 (Gemini Neon, not safe, confidence high): R2-1 must (live: our
  own ticks moved an already bad state, for example `wan_down` to `isp_down`, a line verdict;
  a candidate counted across our ticks) fixed in `PathClassifier::feed`; R2-2 (the stale reset
  keeps the debounce) and R2-3 (F4 of round 1: a clock step back reused old evidence; the
  counter now ends the outage at any tick with link after the gap) fixed with tests; R2-4 doc
  fixed. The fixes follow the reviewer's own fix ideas; no third round (limit of 2 rounds).
- The round-2 nit of 0300 stays different on purpose: ADR 0010 rule 1 and the test
  `an_episode_that_starts_in_our_scan_names_its_state_offline_from_all_its_ticks`.
- Mutation: each of the minimum, the debounce, the own-named state, the live own-tick rule, the
  debounce kept on reset and the eager reset removed fails a test.

## Follow-ups

- Review 0316 F3 (should, CONFIRMED): offline keeps an open episode across a new run within
  `merge_gap_s`; live and `--reclassify` start a new counter. Fix idea: close `a.open` on a run
  change (`ingest.rs`, like `scan_tail_run`). Check golden fixtures for a restart in an outage.
  2026-12-06: done on branch `t3/task-0316-f3` (test fails on the old code, no golden change), NOT
  merged: the second-family review (`.git/handover/0316-f3-review.md`) shows that the split drops
  the observer attribution of the tail (driver reset, suspend, own scan) and counts one outage as
  two incidents, so it can blame the network falsely. Owner decides (HANDOFF "Needs owner"). (decided 1aa52e1: the owner left F3 to the lead, who keeps one episode; `t3/task-0316-f3` stays unmerged; the lost carrier part is fixed d8e45de, task 0324.)
- Review 0316 R2-5 (nit): `isp_known` of an episode counts our own ticks, so a speed test that
  sees the ISP hop can turn `upstream` into `internet` (both beyond the router). Decided
  2026-12-06: no change (second-family review agrees). The hop is known from its first echo
  answer in the run (`HopKnown`), as the live verdict reads it; our load cannot make the hop
  answer. Counting only the ticks that are not our own would make report and live differ (A4).
- Not tested: `Opts::for_session` reads the session debounce (one line). -> 0353.
