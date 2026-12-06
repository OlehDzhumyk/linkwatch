---
id: 0316
title: "1.0 C1: one-path gateway evidence counts only with enough ticks that are not our own activity"
status: todo
priority: p1
size: s
depends: 0300
branch:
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

- [ ] The episode evidence names a layer beyond the router only when it has at least
      `debounce_ticks` bad ticks that are not our own activity; with fewer, the cause is
      `SinglePath` and masking stays.
- [ ] The live rule and the offline rule stay one rule (ADR 0010): the same limit on both sides,
      or a written reason why live already meets it.
- [ ] A table test in `crates/lw-core/src/analyze/tests/one_path_evidence.rs` with the two
      examples above (speed test, scan) gives `SinglePath` offline and live. It fails on the
      code at 1704908.
- [ ] The round-2 nit of 0300 (a 5 s scan and a 3 s tail as `LanDown`, then 22 `WanDown` with an
      answer: live `InternetProblem`, offline `SinglePath`) is decided: the same answer on both
      sides, or a written reason in ADR 0010.
- [ ] A second-family review (verdict logic, owner rule).

## How to check

`sh scripts/verify-changed.sh` in Docker. Mutation: remove the limit; the new table test fails.
