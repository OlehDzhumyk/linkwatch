---
id: 0473
title: cdc_* docks stay paths (MAC check); check lists skipped tethering links (0471 review f1 f2)
status: todo
priority: p2
size: s
depends: 0471
branch: t3/w84-batch1
---

## Why

Review 0471 r1. f1 (should, PLAUSIBLE): `cdc_ether` and `cdc_ncm` are skipped by driver name, but some wired adapters and docks use them (RTL8156 on older kernels, RTL8153 docks, LTE sticks). A cheap finer signal: for `cdc_*` only, skip the link when the MAC is locally administered (bit 0x02 of the first octet); a phone gadget uses a random local MAC, a dock has its vendor OUI. f2 (should): the owner asked for check / advisor text; today only one journal line names a skipped link.

## Done when

- [ ] `cdc_ether` / `cdc_ncm` with a globally administered MAC stay paths; with a local MAC they are skipped. `rndis_host` and `ipheth` stay skipped by driver.
- [ ] `tether.rs` returns the skipped names; `linkwatch check` lists them with the `[[interfaces]]` hint (EN and UK).
- [ ] Red rows first; CHANGELOG line.
- [ ] Owned files: crates/lw-sense/src/link.rs, crates/lw-sense/src/link/**, crates/lw-check/src/host.rs, tasks/0473-tether-dock-and-check.md, CHANGELOG.md

## How to check

Full CI on the CI host; fake sysfs rows: cdc_ncm + vendor MAC kept, cdc_ncm + local MAC skipped.

