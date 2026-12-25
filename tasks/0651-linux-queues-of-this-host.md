---
id: 0651
title: "Linux: packets that wait or drop in the queues of this host"
status: todo
priority: p1
size: m
depends: 0641
branch:
---

## Why

Owner 2026-12-22: collect all possible data first, the analysis comes later. So this task does not wait for a reader. ([docs/design/feature-interaction.md](../docs/design/feature-interaction.md), S2 and section 8). The value is a witness for own load below
the limit of `self_traffic`; it is no new suspect.
Own load can fill the queue of this host. Then delay and loss come before the packet leaves the device.
Owner 2026-12-22: get the maximum from each platform. Source: `docs/design/platform-maximum.md`, L3 of section 3, task 5 of section 10, test LT2.

## Done when

- [ ] The load of the read is measured first (test LT2) and is in the report.
- [ ] Read each 10 s and at an incident; the queue type is stored with the value.
- [ ] Collect only; no golden file changes.
- [ ] The brief has the context list of `docs/process/coordinator.md`. No web UI work.

## How to check

The tests, each red without the change; the checks of AGENTS.md "Verifying".
