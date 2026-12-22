---
id: 0690
title: "Spec: a history of the devices in the home network, with a warning, delete, auto-delete and masking"
status: done
priority: p1
size: m
depends:
branch: t3/task-0690
---

## Why

Owner 2026-12-22: store the devices of the network (IP, MAC, name) as a history, first of all in the home network. With a warning. Delete, automatic delete and masking must be possible, as options. This changes the present rule "counts only" (`crates/lw-sense/src/lan.rs`, row F7 of `docs/design/lan-and-web-collection.md`).

## Done when

- [x] `docs/design/home-devices.md`: which values (IP, MAC, name, maker, first seen, last seen, present or absent, medium, answer time), from which sources without a new permission, on Linux and macOS. Windows: later.
- [x] The rule for "home network" uses the present home mode. A network that is not the home network, or is not known: counts only, until a person confirms the stronger warning for this one network (owner, 2026-12-22, second message). That yes permits only the passive list; the active sweep is a separate switch, off by default.
- [x] The warning: its text in English and Ukrainian, when a person sees it, and how it is confirmed. It says that the list shows who is at home.
- [x] Delete one device, delete all, automatic delete after a period, and masking: exact behaviour, defaults, and what happens to old data, backups and open pages.
- [x] Guests, the support pack, the evidence bundle, alerts and logs never get the raw values: one named test for each.
- [x] The place and format of the store, size per day, how an old version reads it, and an ADR draft.
- [x] Hard cases: a phone that changes its MAC; one device with two addresses; the same IP for two devices; a router that answers for others; a device that is asleep; two linkwatch hosts; a changed home network.
- [x] Code tasks with owned files, and at most 3 decisions for the owner.

Result: [docs/design/home-devices.md](../docs/design/home-devices.md), [ADR 0026](../docs/adr/0026-device-history-in-one-file-after-a-yes-for-each-network.md) (proposed), code tasks 0691 to 0697. Owner 2026-12-22: D1 a, D2 a, D3 a (section 12). The owner accepted the store format too (ADR 0026), 2026-12-22. Code starts after the pause.

## How to check

The owner accepts the specification before code starts (store format and private data).

Files you own: `docs/design/home-devices.md`, `docs/adr/**`, `tasks/**`
