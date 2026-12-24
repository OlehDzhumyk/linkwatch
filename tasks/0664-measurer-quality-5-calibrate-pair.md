---
id: 0664
title: "Measurer quality 5: `calibrate --pair` records two devices side by side"
status: todo
priority: p3
size: m
depends: 0663
branch:
---

## Why

Two devices never read the same signal. A test side by side gives the offset. Step S5 of [docs/design/measurer-quality.md](../docs/design/measurer-quality.md): the request file, the event `calibration`, the screen.
The load test between two devices (0708 to 0716, [docs/design/load-and-pair-tests.md](../docs/design/load-and-pair-tests.md)) is another function: here the devices still do not talk.

## Done when

- [ ] A stopped service gives an error text, not "done".
- [ ] One real pair is recorded before task 0665 fixes its limits (stop point M5 of feature-interaction.md).
- [ ] The brief has the context list of `docs/process/coordinator.md`. No web UI layout.

## How to check

The rows above, each red without the change; the checks of AGENTS.md "Verifying"; the local-Docker check with the private sessions.
