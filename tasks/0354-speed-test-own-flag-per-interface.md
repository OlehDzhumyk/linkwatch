---
id: 0354
title: "Speed test marks only its own interface as own activity"
status: doing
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

- [ ] Decide: per-interface flag, or a written reason in ANALYSIS-MAP D8 why the flag stays global
      (for example a shared uplink). Record the decision here.
- [ ] If per-interface: the sample of the other path has `speedtest_active = false`; a row with a
      test on path A and a `WanDown` run on path B gives a network episode on B; it fails on master.
- [ ] Live, full load and `--reclassify` agree (A4 agreement test stays green).
- [ ] No golden change, or each entry explained (golden-diff-explainer).

## How to check

`TARGET_VOLUME=lw-target-0354 sh scripts/verify-changed.sh`, then full CI.

## Decision (owner, 2026-12-07)

Per-interface flag. A real outage on the other path during a speed test stays network evidence.

## Follow-ups

