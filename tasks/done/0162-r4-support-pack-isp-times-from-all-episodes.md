---
id: 0162
title: R4: support pack names the access line but lists no times (review of 6e80c0b..bc05c78)
status: done
priority: p1
size: s
depends: 
branch: t3/support-pack-isp-episode-times
---

## Why

Opus review 2026-12-02, Must fix, CONFIRMED. `src/support_report/mod.rs:628` sets the "inspect
access line" ask from `line_incidents > 0` (all incidents). The ISP time lists come only from the
newest `MAX_ROWS` (50) rows (`src/support_report/incident_rows.rs:50`). Failing input: 1
`line_problem` episode on day 1, then 50 newer unprovoked episodes of any cause. The pack says
"inspect access line ... at listed UTC timestamps" and `evidence_timestamps` is `[]`. When
`isp_n > 1` the rationale says "The listed times are only the 1 outage(s)" and lists none. The
pack goes to the ISP. Model: Sonnet. Kind: behaviour change (golden diff only if a fixture has
such a case: explain each entry).

## Done when

- [x] `IspStamps` is built from all unprovoked episodes, not from the table rows; `names_line` is `!isp_timestamps.line.is_empty()`.
- [x] A test with 51 episodes (the line one is the oldest) fails without the fix: the ask names the line only with times listed.
- [x] Rejects: that test fails on the old code (run it against `git stash`-free checkout of the parent: show the failure).
- [x] EN and UK strings checked; `--no-default-features` and full CI pass.

## How to check

`TARGET_VOLUME=lw-target-0162 scripts/ci.sh --docker` passes.
