---
id: 0663
title: "Measurer quality 4: `calibrate` uses the same list"
status: todo
priority: p3
size: s
depends: 0660, 0662
branch:
---

## Why

`calibrate` has its own rules, so it can disagree with the report. Step S4 of [docs/design/measurer-quality.md](../docs/design/measurer-quality.md): the list, the texts of 5.3, the limit for Wi-Fi.

## Done when

- [ ] An error counter that nobody can read gives "not read".
- [ ] Wi-Fi with p99 40 ms and median 7 ms gives no warning.
- [ ] The brief has the context list of `docs/process/coordinator.md`. No web UI layout.

## How to check

The rows above, each red without the change; the checks of AGENTS.md "Verifying"; the local-Docker check with the private sessions.
