---
id: 0473
title: cdc_* docks stay paths (MAC check); check lists skipped tethering links (0471 review f1 f2)
status: done
priority: p2
size: s
depends: 0471
branch: t3/w84-batch1
---

## Why

Review 0471 r1. f1 (should, PLAUSIBLE): `cdc_ether` and `cdc_ncm` are skipped by driver name, but some wired adapters and docks use them (RTL8156 on older kernels, RTL8153 docks, LTE sticks). A cheap finer signal: for `cdc_*` only, skip the link when the MAC is locally administered (bit 0x02 of the first octet); a phone gadget uses a random local MAC, a dock has its vendor OUI. f2 (should): the owner asked for check / advisor text; today only one journal line names a skipped link.

## Done when

- [x] `cdc_ether` / `cdc_ncm` with a globally administered MAC stay paths; with a local MAC they are skipped. `rndis_host` and `ipheth` stay skipped by driver.
- [x] `tether.rs` returns the skipped names; `linkwatch check` lists them with the `[[interfaces]]` hint (EN; the UK text moved to task 0479, coordinator 2026-12-10).
- [x] Red rows first; CHANGELOG line.
- [x] Owned files: crates/lw-sense/src/link.rs, crates/lw-sense/src/link/**, crates/lw-check/src/host.rs, tasks/done/0473-tether-dock-and-check.md, CHANGELOG.md

## How to check

Full CI on the CI host; fake sysfs rows: cdc_ncm + vendor MAC kept, cdc_ncm + local MAC skipped.

## Result

- Rule (one place, crates/lw-sense/src/link/tether.rs `tether_driver`): `rndis_host`, `ipheth`
  skipped by driver; `cdc_ether`, `cdc_ncm` skipped only when the MAC is not a vendor MAC (bit
  0x02 of the first octet set, or no `address` read: the phone side). `skipped_tethers_in(root)`
  gives the skipped names and drivers; `list_candidates_in` and it share `physical_names`.
- `linkwatch check` (crates/lw-check/src/host.rs `skipped_tethers`): one INFO line
  `tethering <name>`, detail `USB tethering (<driver>), not measured`, fix
  `to measure it, add [[interfaces]] name = "<name>" to the config`. A link that the config
  names gets no line. INFO: the readiness advisor ignores it (no conclusion changes).
- BLOCKED (only this part; the rest is done): the UK text. `check` items have no language: every check line is English, the CLI
  `check` has no `--lang`, and the web shows check details as they come. A UK line needs a
  language for `check` (main.rs, lw-check lib, or locale files): outside this task's files.
  Decision for the coordinator.
- Other surfaces: `lw-check/src/web_access.rs` reads `list_candidates` (0471 review f3): a
  vendor-MAC dock is now offered as a web-UI address again, a phone is not. Hot-add and auto mode
  read the same list (no change in lw-run).

State table (tether.rs test `usb_tethering_links_are_not_candidates`):

| driver | MAC | result |
|---|---|---|
| `cdc_ncm` | random local (`da:...`) | skipped (phone) |
| `cdc_ncm` / `cdc_ether` | vendor OUI (`00:e0:4c:...`, RTL8153 dock, RTL8156) | path |
| `cdc_ncm` | no `address` file | skipped |
| `rndis_host` | vendor or local | skipped |
| `ipheth` | vendor | skipped |
| `r8152` | local (set by user) | path |
| any, named in `[[interfaces]]` | any | measured; no check line (`resolve_ifaces` does not filter; check test) |

## Coordinator decision (2026-12-10)

The UK text of the check line is not part of 0473: no `linkwatch check` item has a UK text and `check` has no language choice. Task 0479 adds the language choice for all of `check`.
