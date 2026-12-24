---
id: 0661
title: "Measurer quality 2: the 6 h tests and the antenna imbalance"
status: todo
priority: p3
size: m
depends: 0660
branch:
---

## Why

A fault of the adapter that lasts for hours is not seen. Step S2 of [docs/design/measurer-quality.md](../docs/design/measurer-quality.md): Q2 to Q5 and `t_antenna_imbalance` (15 dB, half of 6 h). Step 3 of task 0600 does not make this reason.

## Done when

- [ ] Busy 75 % and receive 90 % for 6 h: M1 still blinds, and no cause names the channel. 5 minutes of it: the cause stays.
- [ ] The usual busy share comes from `usual_busy_levels` (ADR 0025, task 0636). There is no second usual level.
- [ ] The brief has the context list of `docs/process/coordinator.md`. No web UI layout.

## How to check

The rows above, each red without the change; the checks of AGENTS.md "Verifying"; the local-Docker check with the private sessions.
