---
id: 0767
title: "Small faults of the web UI, found while the screen map was written"
status: todo
priority: p3
size: s
depends:
branch:
---

## Why

An agent of agent-kit read the web UI at ccd1d162 and wrote a screen map (branch `trial/ak-ui-docs`, `docs/ui/`, not merged). It repaired nothing.
Seen in a headless browser with the demo data, or read in the code. The linkwatch coordinator did not repeat it: prove each point first.
Part of the UI pass, which is last (owner 2026-12-22). Lines are in `src/web/ui/src/`.

## Done when

- [ ] The text "1 others on it" is correct for one and for many, in both languages (`locale_en.ts:882`).
- [ ] The measurement question shows a name, not a raw point id, for a room that is not in the plan (`points.ts:65`, `measure.ts:131-139`).
- [ ] A tap on a point that is not on the site plan does something, or the point does not look active (`report.ts:484-486`, `main.ts:341-345`). First: is the demo data the only cause?
- [ ] The demo data has the fields of today: `canary` in `report.json`, `sightings` in `scan.json`, `access` in `control.json`. Today three views stop with a script error (`report.ts:198`, `wifi.ts:45,150`, `site_live.ts:25`). A check fails when a needed field is missing again.
- [ ] The answer of an older service without these fields: the report says if a real page can meet it. If yes, the view shows "no data" and does not stop.
- [ ] The hint in the note field of a mark is not cut (`mark.ts:39`, `locale_en.ts:1409`). A door label on the map is not cut at 1440 px.
- [ ] `docs/design/first-screen.md:29-30,45` and the page say the same about "Canary not healthy" (`now.ts:63-74` shows one line). `docs/design/first-run.md:3` says "built", not "spec".
- [ ] The owner decides: do the path cards keep their colours when the data is old? Recommended: no. A colour says "this is so now".

## How to check

Each view with the demo data has no script error. UI check and build from AGENTS.md; `dist` is committed.

Files you own: `src/web/ui/**`, `scripts/ui-demo/**`, `scripts/ui-demo.mjs`, `docs/design/first-screen.md`, `docs/design/first-run.md`, `CHANGELOG.md`, `tasks/0767-*.md`
