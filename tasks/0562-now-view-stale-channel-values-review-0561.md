---
id: 0562
title: No stale channel values in the Now view and in the guest view
status: done
priority: p1
size: xs
depends: 0561
branch: t3/task-0562
---

## Why

Report 0561 and review 0561 r1 f3. Task 0561 fixed the Wi-Fi link card only.

## Done when

- [x] `src/web/ui/src/cards.ts` uses `channel_load` only when its frequency equals the link frequency.
- [x] A guest (no bssid) sees the BSS Load only of an associated access point on the link frequency.

## How to check

UI test rows in `src/web/ui/test/`. Full CI on the CI host.
