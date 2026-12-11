---
id: 0507
title: The web report drops the oldest episodes after 100 and the incident count does not say so
status: done
priority: p2
size: s
depends:
branch: t3/task-0507-report-total
---

## Why

Found by task 0244 (release candidate on the copied 5-day lab session, 2026-12-11). The session
has 124 episodes (55 network, 69 observer). `GET /api/report` sends the newest 100 only
(`MAX_REPORT_EPISODES` in `crates/lw-web/src/api/report.rs`) and no total. The Report view then
shows `100` as the incident count (`inc-count` in `src/web/ui/src/report.ts`), and the 24 oldest
episodes are not in the list. A reader can take "100" for the number of incidents. The support
pack of the same session says "50 of 55" for its own cap (`incident_rows::MAX_ROWS`); the web
says nothing.

Synthetic reproduction (no private data): a session of one Wi-Fi path, 1 s ticks, with 120
separate one-tick `wan_down` drops at least 60 s apart. `GET /api/report?session=<id>` gives
`episodes.len() == 100` and no field with 120; the UI count shows `100`.

## Done when

- [x] The report response has the total number of episodes (new field, ts-rs binding committed).
- [x] The Report view shows "100 of 120" (EN) and the Ukrainian text when the list is cut, and the plain count when it is not.
- [x] A test at the lowest layer fails on base: 120 episodes give 100 rows and a total of 120.
- [x] The brush filter text (`shown / all`) uses the total, or says which number it counts.

## How to check

`FULL=1 ak ci remote` GREEN; UI: `npm run check && npm run build`, commit `dist`.
