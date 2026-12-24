---
id: 0650
title: "Linux: the transmit watchdog of the adapter"
status: done
priority: p2
size: s
depends: 0640, 0667
branch: t3/task-0650
---

## Why

The kernel counts how often an adapter stopped sending. It is direct evidence that this device failed, not the network.
The reader is task 0659 ([docs/design/feature-interaction.md](../docs/design/feature-interaction.md), S3): the driver counts only after a waiting time, so the count comes after the start of the outage.
Owner 2026-12-22: get the maximum from each platform. Source: `docs/design/platform-maximum.md`, L2 of section 3, task 3 of section 10.

## Done when

- [x] The counter of each queue is read with the other counters; a new interface that starts at 0 is no repair.
- [x] The first reading is stored too. Without it "the counter did not grow" is not known.
- [x] The report names the waiting time of the kernel with its source (the default value, and how a driver changes it). Task 0659 needs it.
- [x] A driver without a watchdog gives "missing", never 0 as good news.
- [x] Collect only; no golden file changes.
- [x] The brief has the context list of `docs/process/coordinator.md`. No web UI work.
- [x] A reader that cannot read says so with `reader_state` of 0667, not with a form of its own.

## How to check

The tests, each red without the change; full CI.
