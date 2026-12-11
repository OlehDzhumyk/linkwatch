---
id: 0192
title: R6: the session list and the report give different availability for one session
status: done
priority: p2
size: s
depends: 
branch: t3/implement-task-0192
---

## Why

DECIDED (coordinator for the owner, 2026-12-03): the report's number is the product's availability. The session list must show the same number from the same source.

Live-data test of master (cd54699). Same 5-day session, two numbers:

- Session list and `summary.json` (`availability_pct`): 99.997 %. The monitor counts seconds in
  the debounced verdict (`run/mod.rs`, `verdict_s`). Only 12 s were not `all_ok`.
- Report (`analyze`, web report, support pack): 99.979 % on the Wi-Fi path. 97 s down.

Both are called "availability". The debounce (`debounce_ticks`) hides the 1 s drops, the report
counts every bad tick. The difference is 8 times in downtime, and a person sees both: the
list first, then the report. ARCHITECTURE goal 1 says every surface shows the same result for the
same session.

Failing input (synthetic): a session with one Wi-Fi path, 10 000 ticks, 20 isolated 1 s
`WanDown` ticks (the debounce is 3 ticks, so none becomes a state). `summary.json` written by the live loop
says 100 %. The report says 99.80 %.

Model: Sonnet. Kind: behaviour change. Needs the owner's decision first: which number is the
product's availability, and whether `summary.json` keeps its field (a stored format).

## Done when

- [x] The owner picks one rule; it is written in a doc line (ADR if it changes a stored field).
- [x] The session list shows the same number as the report for a session that has a report, or the field has a different name and label that say what it counts. Two cases still differ (see Result).
- [x] A test builds the failing input and compares the two surfaces. It fails on the old code.
- [x] UI strings in `locale_en.ts` and `locale_uk.ts` if a label changes. API bindings regenerated. No label and no API type changed.

## How to check

`TARGET_VOLUME=lw-target-0192 scripts/ci.sh --docker` passes.

## Result

The live loop writes the report's rule into `availability_pct` (`crates/lw-run/src/summary.rs`).
No stored field, label or API type changed. The two numbers can still differ in two cases. No test
covers them:

- Incidents of the measuring host: the report leaves their ticks out. Only the analyzer finds them.
- A session that continued after a restart: the stored number covers the last run only (as the
  other totals of `summary.json` do).

