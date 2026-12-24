---
id: 0692
title: "Neighbour table over netlink, answer time for each address, a sweep that can stop"
status: todo
priority: p1
size: m
depends: 0690
branch:
---

## Why

Owner 2026-12-22: a history of the devices of a network, with a warning, delete, automatic delete and hiding. The owner accepted the specification (D1 a, D2 a, D3 a) and ADR 0026 on 2026-12-22.
Specification: [docs/design/home-devices.md](../docs/design/home-devices.md), sections 3.5 and 4. The reader today gives MAC addresses without IP and drops the answer time (`lan.rs:63-67`).

## Done when

- [ ] A read of the neighbour table over netlink: interface, address (IPv4 and IPv6), MAC, state. No packet and no new permission. A failed read is an error, not an empty list.
- [ ] The sweep gives the answer time of each address and asks a callback before each group of 32 echoes if it may go on.
- [ ] The rules of a sighting (section 4.1) are a pure function with a table test: first read, new `STALE` entry, old `STALE` entry, `REACHABLE`, `FAILED`, permanent, own address.
- [ ] One MAC with more than 8 IPv4 addresses gets the mark "answers for others".
- [ ] `LanCount` and `LanSample` have the same numbers as before: the present tests do not change. The same number of echoes, 32 at a time, 800 ms.
- [ ] The types print no value in `Debug`. The text at the top of `lan.rs` says what leaves the module now.
- [ ] macOS: the pair file gives "missing: permission"; the placeholder `02:00:00:00:00:00` never becomes a value (test).

## How to check

The tests; the checks of AGENTS.md "Verifying". One read of the table on the lab host: the states and the time of the read go into the report, without addresses.

Files you own: `crates/lw-sense/src/lan.rs`, `crates/lw-sense/src/lan/**`, new `crates/lw-sense/src/neighbours.rs`, new `crates/lw-sense/src/neighbours/**`, `crates/lw-sense/src/rtnl_events.rs` (visibility only), `crates/lw-sense/src/rtnl_events/**`, `crates/lw-sense/src/lib.rs`, `CHANGELOG.md`, `tasks/0692-*.md`
