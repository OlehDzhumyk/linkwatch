---
id: 0650
title: "Linux: the transmit watchdog of the adapter"
status: todo
priority: p2
size: s
depends: 0640
branch:
---

## Why

The kernel counts how often an adapter stopped sending. It is direct evidence that this device failed, not the network.
Owner 2026-12-22: get the maximum from each platform. Source: `docs/design/platform-maximum.md`, L2 of section 3, task 3 of section 10.

## Done when

- [ ] The counter of each queue is read with the other counters; a new interface that starts at 0 is no repair.
- [ ] A driver without a watchdog gives "missing", never 0 as good news.
- [ ] Collect only; no golden file changes.
- [ ] The brief has the context list of `docs/process/coordinator.md`. No web UI work.

## How to check

The tests, each red without the change; full CI.
