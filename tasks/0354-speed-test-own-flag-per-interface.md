---
id: 0354
title: "Speed test marks only its own interface as own activity"
status: done
priority: p2
size: s
depends:
branch: t3/w8-tick
---

## Why

ANALYSIS-MAP D8 (0342 r1 extra). The live tick marks every path with `speedtest_active`, but the
speed test runs on one interface at a time (`lw-run` background loop). A real outage on the other
path in that window counts as own activity: no layer verdict, no episode against the network.
The observer rule only protects the interface the test loads. Whether the global flag is on purpose
is not verified.

## Done when

- [x] Decide: per-interface flag, or a written reason in ANALYSIS-MAP D8 why the flag stays global
      (for example a shared uplink). Record the decision here.
- [x] If per-interface: the sample of the other path has `speedtest_active = false`; a row with a
      test on path A and a `WanDown` run on path B gives a network episode on B; it fails on master.
- [x] Live, full load and `--reclassify` agree (A4 agreement test stays green).
- [x] No golden change, or each entry explained (golden-diff-explainer).

## How to check

`TARGET_VOLUME=lw-target-0354 sh scripts/verify-changed.sh`, then full CI.

## Decision (owner, 2026-12-07)

Per-interface flag. A real outage on the other path during a speed test stays network evidence.

## Done (2026-12-07)

- `SpeedTestFlag` (`lw-run/src/speedtest_flag.rs`) holds the interface of the running test; the
  scan loop and the LAN sweep still wait for a test on any interface.
- `TickFacts::stamp` sets `speedtest_active` only on that interface. Row
  `tick::speedtest_tests::a_speed_test_on_one_path_leaves_an_outage_on_the_other_path_network_evidence`:
  red with the base rule (eth0 episode `ObserverConfirmed`, flag true), green after (`Network`).
- A4: the flag is a recorded field; full load and `--reclassify` read it (the row checks both).

## Follow-ups

- The doc of `Sample::speedtest_active` in `lw-model/src/model.rs` still says "ANY interface". Its
  text is copied into the ts-rs binding `src/web/ui/src/api/Sample.ts` (stack w8-ui owns it), so
  the doc and the binding must change together.

