---
id: 0690
title: "Spec: a history of the devices in the home network, with a warning, delete, auto-delete and masking"
status: todo
priority: p1
size: m
depends:
branch:
---

## Why

Owner 2026-12-22: store the devices of the network (IP, MAC, name) as a history, first of all in the home network. With a warning. Delete, automatic delete and masking must be possible, as options. This changes the present rule "counts only" (`crates/lw-sense/src/lan.rs`, row F7 of `docs/design/lan-and-web-collection.md`).

## Done when

- [ ] `docs/design/home-devices.md`: which values (IP, MAC, name, maker, first seen, last seen, present or absent, medium, answer time), from which sources without a new permission, on Linux and macOS. Windows: later.
- [ ] The rule for "home network" uses the present home mode. Another network, also a public one: the same data are possible (owner 2026-12-22), after a warning of its own and with a recommendation. There the yes permits only what the host sees already; the active sweep is a separate switch, off by default (owner 2026-12-22). Before the person confirms, or when the network is not known: counts only.
- [ ] The warning: its text in English and Ukrainian, when a person sees it, and how it is confirmed. It says that the list shows who is at home.
- [ ] Delete one device, delete all, automatic delete after a period, and masking: exact behaviour, defaults, and what happens to old data, backups and open pages.
- [ ] Guests, the support pack, the evidence bundle, alerts and logs never get the raw values: one named test for each.
- [ ] The place and format of the store, size per day, how an old version reads it, and an ADR draft.
- [ ] Hard cases: a phone that changes its MAC; one device with two addresses; the same IP for two devices; a router that answers for others; a device that is asleep; two linkwatch hosts; a changed home network.
- [ ] Code tasks with owned files, and at most 3 decisions for the owner.

## How to check

The owner accepts the specification before code starts (store format and private data).

Files you own: `docs/design/home-devices.md`, `docs/adr/**`, `tasks/**`
