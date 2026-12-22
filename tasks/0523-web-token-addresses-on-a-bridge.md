---
id: 0523
title: "`web token` lists the UI address also when the host address is on a bridge or another non-physical interface"
status: done
priority: p2
size: xs
depends:
branch: t3/task-0523
---

## Why

Journey audit J1 (task 0517, gap G6). `sudo linkwatch web token` takes the addresses to open from
`web_access::up_ipv4` (`crates/lw-check/src/web_access.rs`), which reads only physical interfaces
(`lw_sense::link::list_candidates`: a `device` link in sysfs, no virtual name) that are `up`.
A host whose LAN address is on a bridge (for example `br0` on a host with virtual machines) or on
an interface with operstate `unknown` gets "No interface has an IPv4 address now: connect the
device to the network", and `--qr` prints no QR, while the UI listens on `0.0.0.0:8080` and
answers. Seen in a container run on 2026-12-13 (the only interface was not physical). Kind:
behaviour (CLI text). Model: Sonnet.

## Done when

- [x] The address list of `web token` comes from every interface with an IPv4 address that is
      not loopback and not a container or VPN interface (the worker names the rule, and reuses
      the virtual-name rule of `lw-sense` for what it leaves out). Interfaces of `[[interfaces]]`
      always show.
- [x] Physical interfaces come first, so the first address (and the QR) stays the same on a
      plain host.
- [x] A test with a fake sysfs (as `list_candidates_in`): a bridge with an address and no
      physical interface with an address gives one URL. It fails on master.
- [x] CHANGELOG `Unreleased`.

## How to check

`cargo test` on the CI host. Restore the physical-only filter: the bridge test fails.
