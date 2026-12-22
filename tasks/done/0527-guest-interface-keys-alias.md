---
id: 0527
title: "Guest view: alias MAC-form interface keys in live JSON; keep aliased keys in summary maps"
status: done
priority: p2
size: s
depends: 0518
branch: t3/task-0527
---

## Why

Review 0518 r1:
- f2: the guest report, export and compare JSON name a `wlx`/`enx`/`wwx` path by its alias, but
  the keys of `/api/status`, `/api/minutes` and the live feed still give the raw name (and its
  MAC). The leak is older than 0518. A guest UI join by name can also fail.
- f1: `guest_view::scrub_value` removes each JSON key that `scrub_text` changes. A MAC-form name
  is now such a key, so a guest loses that path's entries in the `summary.json` maps
  (`state_seconds`, `transitions`, `no_link_s`). Nothing leaks; data is hidden without reason.

## Done when

- [x] A guest sees the same alias (from the one masker in lw-model) as the key of a MAC-form path in `/api/status`, `/api/minutes` and the live feed.
- [x] `scrub_value` renames a MAC-form key to its alias; it removes only keys that hold private data.
- [x] A guest test for each route fails on the code of 0518 and passes with the fix. The owner view does not change.

## How to check

The guest route tests; `ak check fast`; full CI.
