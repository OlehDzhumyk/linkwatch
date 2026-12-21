---
id: 0577
title: Several meters agree on the network; meter and console roles (spec)
status: todo
priority: p2
size: m
depends:
branch:
---

## Why

Owner 2026-12-21: several computers with linkwatch must agree on the network, without UI at first, so that they do not overload it or drift apart. The one that can measure better must be chosen. The owner also asked about a separate meter and manager, and how to install each.

## Proposal (coordinator, not approved)

- Find peers on the local network. Trust only a paired peer (own narrow key, after tasks 0565-0566). Presence on the network is not enough.
- Announce active load (speed test) so that peers do not blame the network. One speed test at a time.
- Choose the better meter by the same score on each host; it gets the shared heavy work. Change only on a clear advantage.
- Measure and record the clock offset between peers. Do not set the system clock. Do not synchronise data stores.
- Each meter measures alone when the peer is gone.
- One program with roles, not two programs: meter (daemon) and console (views and controls meters). The console is never necessary for measuring.

## Done when

- [ ] A spec answers: discovery, trust, load announcement, election, clock offset, roles and names, installation of each role.
- [ ] The owner approves the spec. No code before that.

## How to check

The owner reviews the spec. Write it when a second measuring computer exists.
