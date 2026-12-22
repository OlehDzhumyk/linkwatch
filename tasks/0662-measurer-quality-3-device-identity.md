---
id: 0662
title: "Measurer quality 3: the session says which adapter and driver measured"
status: done
priority: p2
size: s
depends: 
branch: t3/task-0662
---

## Why

Without the adapter, driver and kernel nobody knows if two sessions come from the same measuring device. Owner 2026-12-22: collect all possible data first, the analysis comes later. So this task does not wait for a reader. Collect only. Step S3 of [docs/design/measurer-quality.md](../docs/design/measurer-quality.md).

## Done when

- [x] `meta.json` has the identity of the adapter. An old session gives "adapter not known", not "same adapter".
- [x] Guests and the support pack do not get a serial number or a MAC. One test for each.
- [x] The brief has the context list of `docs/process/coordinator.md`. No web UI layout.

## How to check

The rows above, each red without the change; full CI; the local-Docker check with the private sessions.
