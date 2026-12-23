---
id: 0679
title: "macOS observer, part 2: Wi-Fi, host, addresses, kernel TCP values (M4 to M10)"
status: todo
priority: p1
size: m
depends: 0678, 0642, 0700
branch:
---

## Why

Owner 2026-12-22: "треба збирати всі дані які можем на кожній платформі". Part 2 of task 0407, also with the sources of the same section that the plan put last (M7 to M10).

## Done when

- [ ] M4, M5, M6, M7, M9 and M10 are in the session, with the traps of section 4.2.
- [ ] M8 (adapter went away) is collected; it proves `driver_reset` only after test MT1. MT1 to MT4 do not run on the development Mac (owner 2026-12-22); without them the value says "not proved".
- [ ] Section 4.5 item 6: values that a Mac cannot give say `platform` or `permission`.

## How to check

A session on the development Mac; full CI.

Files you own: `crates/lw-sense/**`, `crates/lw-run/src/**`, `crates/lw-check/src/**`, `Cargo.toml`, `Cargo.lock`, `docs/design/platform-maximum.md`, `CHANGELOG.md`
