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

## Owner decisions (2026-12-21)

Accepted: one program with two roles (meter and console); the console is a browser for now.
The owner asked whether the console can set roles by hand: yes, as an override of the automatic choice.

## Cases the spec must answer, with the draft answer

Owner 2026-12-21 asked to record them. The spec confirms or changes each one.

| Case | Draft |
|---|---|
| Role set by hand | Automatic by default; the console can pin a role and shows why a meter was chosen |
| The pinned meter is gone | Automatic choice for that time; the console shows it |
| Two consoles set different things | The last decision wins; show who and when |
| Different versions | Each keeps measuring; shared work only when compatible; the console offers an update |
| A meter moves to another network | Stays paired; coordinates only with meters on the same network |
| Discovery is blocked (isolation, firewall, other subnet) | Add the meter by address |
| A lost or sold meter | "Forget" on the console applies to all; an offline meter gets it when it returns |
| A laptop on battery or in sleep | No shared heavy work |
| Start and stop | One button for all meters; each has its own place name. Most important case: compare needs the same time |
| Data | Open in the spec: what a console reads and what stays on the meter |
