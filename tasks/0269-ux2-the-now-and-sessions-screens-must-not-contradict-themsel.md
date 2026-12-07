---
id: 0269
title: UX2: the Now and Sessions screens must not contradict themselves or show stale data as live
status: doing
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

- [ ] The empty text follows the cause.
- [ ] An open bad episode is listed while it lasts.
- [ ] Stale data greys the headline and says when the last data came; control buttons are disabled.
- [ ] Arch review 10 S1: delete `hero.host_stalled` (same text as `vc.live_host_stalled`); `now.ts` reads `vc.live_host_stalled`.
- [ ] Arch review 10: extract parts of `cards.ts` `pathRow` (about 86 lines) before adding rows.
- [ ] Owned files: src/web/ui/**, CHANGELOG.md

## How to check

Synthetic data only (demo or a test). Full CI passes.
