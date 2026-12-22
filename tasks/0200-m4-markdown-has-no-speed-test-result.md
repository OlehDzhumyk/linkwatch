---
id: 0200
title: M4: Markdown report and support pack show no speed test result
status: done
priority: p3
size: s
depends: 
branch: t3/task-0295
---

## Why

Live-data test of master (cd54699). The session has 24 speed tests. The report JSON and the web
report hold `speed_med_mbps`, `speed_peak_med_mbps`, `speed_tests` and the loaded RTT per
interface. The Markdown report has no speed line. The support pack JSON has `speed_med_mbps`, but the
`md`, `html` and `text` packs show only the loaded RTT. A person who reads the CLI report or
the pack does not see the measured speed.

Failing input (synthetic): one path with 3 speed tests (100, 110, 120 Mbit/s). Expected: the
Markdown finding line or a table cell has the median (110) and the number of tests. Today: no
mention.

Model: Sonnet. Kind: behaviour change (Markdown and pack text; EN and UK strings for the pack).

## Done when

- [x] Markdown has the median speed and the test count per interface that has tests.
- [x] The support pack has the same value (EN and UK).
- [x] Test with the 3-test input; fails on the old code.

## How to check

`TARGET_VOLUME=lw-target-0200 scripts/ci.sh --docker` passes.
