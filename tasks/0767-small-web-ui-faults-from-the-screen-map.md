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

An agent of agent-kit read the web UI at ccd1d162 and wrote a screen map (`docs/ui/`, on master since 0855). It repaired nothing.
Seen in a headless browser with the demo data, or read in the code. The linkwatch coordinator did not repeat it: prove each point first.
Part of the UI pass, which is last (owner 2026-12-22). Lines are in `src/web/ui/src/`.

Correction, 2026-12-26 (backlog check; it wins over the text of this file): the lines are now `locale_en.ts:889` ("1 others") and `:1421` (note hint).

## Done when

- [ ] The text "1 others on it" is correct for one and for many, in both languages (`locale_en.ts:882`).
- [ ] The measurement question shows a name, not a raw point id, for a room that is not in the plan (`points.ts:65`, `measure.ts:131-139`).
- [ ] A tap on a point that is not on the site plan does something, or the point does not look active (`report.ts:484-486`, `main.ts:341-345`). First: is the demo data the only cause?
- [ ] The demo data has the fields of today: `canary` in `report.json`, `sightings` in `scan.json`, `access` in `control.json`. Today three views stop with a script error (`report.ts:198`, `wifi.ts:45,150`, `site_live.ts:25`). A check fails when a needed field is missing again.
- [ ] The answer of an older service without these fields: the report says if a real page can meet it. If yes, the view shows "no data" and does not stop.
- [ ] The hint in the note field of a mark is not cut (`mark.ts:39`, `locale_en.ts:1409`). A door label on the map is not cut at 1440 px.
- [ ] A fault of the measuring computer without `host_stalled` does not leave the network verdict as the title (`docs/design/first-screen.md`, rule 2; ui-pass U7). The words are those of ui-pass U1, not "canary".
- [ ] The path cards have no colours when the data is old (`pathRow` in `cards.ts`). Decided: ui-pass, decision 5.

- [ ] The event list has words for `manager`, `public_addr`, `reader_state`, `radio_notice`, `router_facts`, `late_reply` and `reply_ttl` (`describe` in `format.ts`, the default case shows the code; confirmed in the review of 0855). `CASES` of `src/web/ui/test/event_kinds.mjs` has them.
- [ ] Row NOW-S28 of `docs/ui/now.md`: "all paths fail at the ISP hop or beyond, and no path proves an answer of the router" (`cross_path.rs:123-165`; review of 0855, f1).

## How to check

Each view with the demo data has no script error. UI check and build from AGENTS.md; `dist` is committed.

Files you own: `src/web/ui/**`, `scripts/ui-demo/**`, `scripts/ui-demo.mjs`, `docs/design/first-screen.md`, `CHANGELOG.md`, `tasks/0767-*.md`
