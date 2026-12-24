---
id: 0652
title: "`compare`: values with the same name and another meaning on two platforms"
status: todo
priority: p3
size: m
depends: 0648, 0630
branch:
---

## Why

First only the values that `compare` reads today ([docs/design/feature-interaction.md](../docs/design/feature-interaction.md), S9). The others need no code before a second platform exists.
Retries, noise, rate or error counters have the same name on Linux, macOS and Windows but another meaning. A direct comparison gives a false result.
Owner 2026-12-22: get the maximum from each platform. Source: `docs/design/platform-maximum.md`, section 6 (traps 2 to 14), task 8 of section 10.

## Done when

- [ ] One table in the code says for each value: compare, compare after a conversion, or do not compare.
- [ ] Each trap 2 to 14 that `compare` uses today has a test; the others are in the table with a reason.
- [ ] Two Linux sessions give the same result as before.
- [ ] The brief has the context list of `docs/process/coordinator.md`. No web UI work.

## How to check

The tests, each red without the change; the checks of AGENTS.md "Verifying".
