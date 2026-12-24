---
id: 0822
title: "Rests of 0751: one place for the address form rule, and the IPv6 probe results in the bundle"
status: todo
priority: p3
size: s
depends: 0751
branch:
---

## Why

Round 1 of the review of 0751 (`reviews/2026-12-24-0751-*`, f6 and f9), and a follow-up of its worker.

## Done when

- [ ] `holds_private` is in one place, `lw-model`. The bundle (`redact.rs`) and the guest view (`guest_view.rs`) both use it.
- [ ] A guest keeps the `not_seen` entry of a path with a name such as `br-<12 hex>` when `links[].iface` of the same line shows this name. Or both hide it. The two places agree.
- [ ] The bundle has the results of the IPv6 probes (`gw6`, `net6`, `tcp6`, `dns6`, `dns6_class`): ok, time and error code, no address. Each new value has a doc comment: meaning, unit, what "absent" means.

## How to check

The checks of AGENTS.md "Verifying". The guest output of a normal interface name stays equal.

Files you own: `crates/lw-model/src/**`, `crates/lw-store/src/evidence/**`, `crates/lw-web/src/api/guest_view.rs`, `crates/lw-web/src/api/guest_view/**`, `crates/lw-web/src/api/tests/**`, `CHANGELOG.md`, `tasks/0822-*.md`
