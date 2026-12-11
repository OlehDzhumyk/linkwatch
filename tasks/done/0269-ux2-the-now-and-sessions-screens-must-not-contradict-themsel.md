---
id: 0269
title: UX2: the Now and Sessions screens must not contradict themselves or show stale data as live
status: done
priority: p1
size: m
depends:
branch: t3/w8-ui
---

## Why

UI/UX critic, task 0267 (2026-12-06, synthetic demo only).
1. A 3 h session without records says "after the first minute".
2. The headline says "Wi-Fi problem" while Recent incidents says 0.
3. After the server stops, the old verdict stays as if live; the only signs are a small dot and a pill below the fold.

## Done when

- [x] The empty text follows the cause.
- [x] An open bad episode is listed while it lasts.
- [x] Stale data greys the headline and says when the last data came; control buttons are disabled.
- [x] Arch review 10 S1: delete `hero.host_stalled` (same text as `vc.live_host_stalled`); `now.ts` reads `vc.live_host_stalled`.
- [x] Arch review 10: extract parts of `cards.ts` `pathRow` (about 86 lines) before adding rows.
- [x] Owned files: src/web/ui/**, CHANGELOG.md

## How to check

Synthetic data only (demo or a test). Full CI passes.

## Result

`scripts/check-ui.mjs` renders the built modules on a small fake DOM (`src/web/ui/test/`):
`checkStale`, `checkNoDataText`, `checkOpenEpisode` failed on bcd4940 (8 failures) and pass.
Stale: `state.isStale` (60 s, as the old `conn.stale` pill); the control buttons are
`switch-pt-btn` and `meas-open` (the only buttons that ask the monitor to act on the session).
An open run comes from the live path state (`IfaceStatus.state`, `state_since`) when no report
episode of that interface ends after its start; none under `host_stalled`.
Round 2 (review r1 F2, F3): a change of the stale state also renders the session list and the
recent incidents again (`checkStaleSessionRow`). While data is stale no run is listed as open: it
is hidden, not greyed, because its age would count from now, not from the last data
(`checkStaleOpenRun`).
