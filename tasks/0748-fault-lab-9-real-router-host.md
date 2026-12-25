---
id: 0748
title: "Fault lab 9: a second computer as the router"
status: blocked
priority: p3
size: m
depends: 0745
branch:
---

## Why

Only real hardware shows drivers, radio, suspend and a Mac as the measured computer. It needs decision 5 and the owner's yes for each run.
Specification: [docs/design/fault-lab.md](../docs/design/fault-lab.md), section 6, level (d), and [docs/FAULT-LAB.md](../docs/FAULT-LAB.md), concept 1. The owner accepted the design on 2026-12-23. It waits for a second computer.

## Done when

- [ ] A one-page plan for the owner comes first: what changes on which computer, how long, how to go back by hand without a network. No command runs before the yes.
- [ ] Both paths of the measured computer go through the router host. Test: the harness compares the gateway MAC of both paths and stops if they differ. A setup with only Ethernet behind it is red here.
- [ ] A timer on the router host restores its old network after 30 min without a sign of life from the harness. Test: end the harness during a fault.
- [ ] The clock offset of the two computers is measured before and after. The scorer makes its window larger by the uncertainty. Test with an offset of 3 s.
- [ ] First set: N1 to N6, one deauth, one suspend of the measured computer, 5 runs each. The report says "first look", not a rate.
- [ ] The Wi-Fi of the owner's Mac stays on during all work.
- [ ] Sessions and truth stay local. Nothing of them is committed.

## How to check

The owner is present for the first run. The network of the router host is the same before and after.

Files you own: `tools/fault-lab/router/**` (new), `docs/FAULT-LAB.md`, `tasks/0748-*.md`
