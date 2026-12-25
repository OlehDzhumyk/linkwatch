---
id: 0713
title: "Load test 6: one real pair, six runs, then fix the limits"
status: blocked
priority: p3
size: s
depends: 0711, 0684
branch:
---

## Why

Blocked, 2026-12-25: it waits for two real devices (owner).

All limits of section 5.1 are estimates. One real pair shows if they separate a slow device, the cable and the Wi-Fi. This is a stop point: 0714 and 0715 wait for it.
The owner accepted [docs/design/load-and-pair-tests.md](../docs/design/load-and-pair-tests.md) (2026-12-22).
Specification: section 5.1 of that document.

## Done when

- [ ] A person is present and agreed to about 6 minutes of full Wi-Fi. Never on a host that records a session that must stay clean.
- [ ] Six runs, in two sessions of three with an hour between them (the limit is 6 permits per hour): 2 with one device on a cable, 2 with both on a cable, 1 with both on Wi-Fi, 1 with a slow device (a small computer, or a program that uses one core).
- [ ] The table with the numbers of each run is in the spec, without addresses, names and models. Each limit of 5.1 is confirmed, changed or removed, with the number that decided.
- [ ] The run with the slow device gives "At least N". If it does not, 0714 stays blocked and this file says why.
- [ ] The missed ticks and late ticks of the service in the six runs are in the table. More than 1 late tick per run: the load needs a lower priority first.
- [ ] The second device is a Linux computer, or a Mac after 0678. Both are paired (0719).
- [ ] Written down for each run: which device had the open port, and if the roles changed.
- [ ] The brief has the context list of `docs/process/coordinator.md`. No web UI layout.

## How to check

The table in the spec. The raw sessions stay in `testdata/golden/local-*`.

Files you own: `docs/design/load-and-pair-tests.md`, the limits in `crates/lw-core/src/analyze/load_place.rs`, `tasks/0713-*.md`
