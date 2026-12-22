---
id: 0641
title: "Kernel time stamps of our echo probes: collect the delay of this host"
status: todo
priority: p1
size: m
depends: 0639
branch:
---

## Why

A slow host makes the network look slow. The kernel can say how long our own program waited.
The owner accepted this source on 2026-12-22 (task 0639). Specification: `docs/design/measurer-quality.md`, section 6.2, step A1 of section 6.5.

## Done when

- [ ] `host_ms` of each echo probe is stored as section 6.2 says; no stamp gives no field, never 0.
- [ ] The option socket stays open for the whole run; no `SO_TIMESTAMP` and no `SO_TIMESTAMPNS`.
- [ ] The probe result does not change when a stamp is missing or impossible.
- [ ] The load is measured on the CI host (system calls and CPU time per hour) and is in the report.
- [ ] No golden file changes; bindings are generated.
- [ ] The row of step A1 in section 6.5 is a test, red without the change.

## How to check

The tests of the step; full CI.
