---
id: 0531
title: "Statistics panel loads when the page opens, not only after a session is picked"
status: done
priority: p1
size: s
depends: 0522
branch: t3/task-0531
---

## Why

Owner 2026-12-13: "Statistics takes long to load". Measured on the lab host: `GET /api/stats`
answers in 1-1.5 ms (2.5 KB). The UI never asks at start: `loadStats()` runs only on the
`session-selected` event (`src/web/ui/src/main.ts`, with minutes, events, report and evidence)
and on a change of the period select. The boot sequence (`main.ts`, after `loadStatus`) has no
`loadStats()`, and a hash route with a session does not dispatch `session-selected` on the first
load. So the panel stays empty until the person picks a session or changes the period; then it
shows at once, while the report of that session can take 5 s. The comment of `initStats` ("the
first load comes with the session list") is not true. The panel also has no loading state.

## Done when

- [x] The panel loads once at start (with the session list) and again every 5 minutes, like the session list; a change of session does not need to reload it (stats are of all sessions), or reloads it without waiting for other loads.
- [x] The panel shows a short loading line until the first answer, and the existing error state on failure.
- [x] A UI test (src/web/ui/test) fails when the boot sequence does not call the stats load.
- [x] CHANGELOG `Unreleased`; dist rebuilt.

## How to check

`npm run check` and the UI tests; open the page: the panel fills without a click.
