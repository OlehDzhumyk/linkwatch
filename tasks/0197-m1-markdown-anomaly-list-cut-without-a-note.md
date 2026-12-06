---
id: 0197
title: M1: the Markdown anomaly list stops at 100 lines without a note
status: done
priority: p3
size: xs
depends: 
branch: t3/markdown-anomaly-list-cap
---

## Why

Live-data test of master (cd54699). The JSON report of a 5-day session has 396 anomalies. The
Markdown report (`analyze/markdown.rs`, `r.anomalies.iter().take(100)`) prints the first 100 and
stops. No line says that 296 are left out. The list is grouped by metric, so the last metric
(channel busy) stops on day 1 and a reader thinks the channel was quiet on the other days.

Failing input (synthetic): a report with 150 anomalies of one metric. Expected: 100 lines and a
last line "... 50 more anomalies not shown" (the security list already does this, 200 lines).
Today: 100 lines and nothing.

Model: Sonnet. Kind: behaviour change (Markdown text; golden diff only if a fixture has more than
100 anomalies).

## Done when

- [x] The list ends with a count of the omitted anomalies when it is cut.
- [x] The cut keeps the biggest anomalies, or the doc says why the first 100 are right.
- [x] Test with 150 anomalies; fails on the old code.

## How to check

`TARGET_VOLUME=lw-target-0197 scripts/ci.sh --docker` passes.
