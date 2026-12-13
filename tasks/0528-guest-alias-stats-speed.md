---
id: 0528
title: "Guest view: alias MAC-form interface names in /api/stats and /api/speed"
status: todo
priority: p2
size: s
depends: 0527
branch: t3/task-0528
---

## Why

Review 0527 r1:
- f1: a guest still gets the raw `wlx`/`enx`/`wwx<MAC>` name from `/api/stats`
  (`StatsPath.iface`, `StatsPathChange.iface`) and `/api/speed` (`SpeedResult.iface`). The leak
  is older than 0527.
- f2: `/api/minutes?iface=` matches only the raw name; a guest who sends the alias gets an empty map.
- f3: `/api/sessions/{id}/events` gives the alias to a guest, but no guest route test covers it.

## Done when

- [ ] A guest reads the alias (through `lw_model::alias_mac_names`, no new pattern) in `/api/stats` and `/api/speed`; the owner view does not change.
- [ ] `/api/minutes?iface=<alias>` works for a guest; a raw MAC-form name from a guest matches nothing.
- [ ] Guest route tests for `/api/stats`, `/api/speed`, `?iface=` and session events fail on the code of 0527 and pass with the fix.

## How to check

The guest route tests; `ak check fast`; full CI.
