---
id: 0580
title: "Busy channel follow-ups: failed trigger keeps a scan mark; missing tests"
status: todo
priority: p2
size: s
depends: 0558
branch:
---

## Why

Review r2 of 0558 and its report.

## Done when

- [ ] A failed or refused scan trigger does not set `own_start`: the next channel loss and survey reading are not treated as our own (`crates/lw-run/src/busy_channel/own_scan.rs`). The test fails on the current code.
- [ ] `begin_own_scan` does not set `scanning_ifaces` before it checks the distance to the last scan.
- [ ] A red run shows that the round 2 tests of 0558 fail without their fixes, or the task says why not.
- [ ] `wifi_scan_blocking` has a direct test, or the task says why not.
- [ ] The evidence test tells a missing `reason` from `null`.

## How to check

Full CI.
