---
id: 0577
title: Several meters agree on the network; meter and console roles (spec)
status: doing
priority: p2
size: m
depends:
branch: t3/design-console-and-meters
---

## State

The spec is written: [docs/design/console-and-meters.md](../docs/design/console-and-meters.md), draft for the owner, 2026-12-22. It has four decisions (D1 to D4) at the top.
The steps are tasks 0717 to 0727. It answers each case below; where it changes a draft answer, its section 13 says so. No code before the owner accepts it.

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

- [x] A spec answers: discovery, trust, load announcement, election, clock offset, roles and names, installation of each role.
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

## Addition of the owner (2026-12-22): the console approves a load test

The console is also the one that agrees a load test between two meters (0708 to 0716). The mechanism that makes a device the
console gives this right too. Proposal: [docs/design/load-and-pair-tests.md](../docs/design/load-and-pair-tests.md), section 7.1. The spec must also answer:

| Case | Draft |
|---|---|
| Right to start a load test | A right of its own; a console that can only view does not have it |
| Trust between two meters | None. The console gives both a permit for one test |
| The console disappears during a test | Each meter stops by its own clock |
| The other meters of the home | The console tells them the time of the load |
| The console is a browser and must reach two meters | The browser talks only to the console, a service on one device. That service talks to the meters (section 2 of the spec) |
| No console yet, or a meter that is not paired | Closed (owner, 2026-12-22): **no typed code**, also not as a second way. One confirmation when a device is added to the console is accepted. A device that is not paired cannot take part |

This spec comes before task 0708.
