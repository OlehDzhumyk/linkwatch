---
id: 0841
title: "A driver reload gives no false \"no scan\" for the last 500 ms"
status: todo
priority: p3
size: s
depends: 0825
branch:
---

## Why

Review of 0825, round 1 (f4 and f6). The scan listener looks for a new interface index at most every 500 ms.
A tick that ends between the reload and the look can say "no scan" although the listener is deaf. Two ticks are possible for one reload.
Also, a name that is away for a moment and returns with the same index ends its running scan too early.

## Done when

- [ ] f4: a tick that ends before the listener looked again says "not known", not "no scan" (`ScanWatch::of_tick`). Without a reload each value is the same as before.
- [ ] f6: an adapter that returns with the same index does not end a scan that still runs, or the rest of that scan is "not known".
- [ ] The limits of 0825 in `docs/LIMITS.md` and in the comments are deleted or corrected.
- [ ] A real reload of the driver on a Linux host with Wi-Fi shows the values of the ticks around it. This needs a yes of the owner for the host. Without it, the report says "not checked".

## How to check

The tests for f4 and f6, each red without the change. No golden file changes.

Files you own: `crates/lw-run/src/scan_watch.rs`, `crates/lw-run/src/wifi_tasks/**`, `docs/LIMITS.md`, `CHANGELOG.md`, `tasks/0841-*.md`
