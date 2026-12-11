---
id: 0510
title: The Now view counts network incidents from the cut list of 100 episodes
status: done
priority: p2
size: s
depends: 0507
branch: t3/task-0510-now-count
---

## Why

Found by task 0507 (2026-12-11) and its review (reviews/2026-12-11-0507-claude-opus-5-5.md).
`renderNowIncidents` (`src/web/ui/src/now.ts`) sets the `now-inc-count` badge to the number of
`network_caused` episodes in `rep.episodes`. The API sends the newest 100 episodes only
(`MAX_REPORT_EPISODES`), so a running session with more than 100 episodes shows too low a count.
The copied 5-day lab session has 124 episodes (task 0244).

Review 0507 f1: with the brush on old episodes that are not in the cut list, the Report list says
"No outage or stall episodes detected in this session" (`report.inc_empty`), which is false.
Review 0507 f3: `Math.max(rep.episodes_total, listed)` in `report.ts` depends on a NaN compare when
the field is missing; use `rep.episodes_total ?? listed`.

## Done when

- [x] The Now badge shows the network-caused count of the whole session, not of the cut list; a test fails on base with more than 100 episodes.
- [x] A brush range with no listed episode in a cut list says that older episodes are not in the list (EN and natural UK text), not "no episodes in this session".
- [x] `episodes_total ?? listed` in `report.ts`.
- [x] Round 2 (review 0510 f1, f2): an open run covered by a network episode not in the list is not counted again (`ReportIface.network_last_end`); the Now list names the older network incidents when the newest 100 hold none.

## How to check

`FULL=1 ak ci remote` GREEN; UI: `npm ci --ignore-scripts && npm run check && npm run build`, commit `dist`.
