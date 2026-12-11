---
id: 0471
title: USB tethering interfaces (usb0, rndis) are not paths by default (owner 2026-12-09)
status: done
priority: p1
size: s
depends:
branch:
---

## Why

Owner questionnaire 2026-12-09: USB tethering interfaces (`usb0`, RNDIS, CDC-ether gadget links) can become a measured path. Owner choice: ignore them by default; a user who lists one in the config gets it measured.

## Done when

- [x] Auto-detect and hot-add skip USB tethering links (driver `rndis_host`, `ipheth`, `cdc_ether`, `cdc_ncm`; the sysfs driver decides, the name does not: see the state table).
- [x] An interface named in the config is still measured.
- [x] The skip is one info log line at start or hot-add (owner brief: no new `Msg` code, verdict or UI string, so no EN/UK text).
- [x] Red test first; CHANGELOG line.
- [x] Owned files: crates/lw-sense/src/link.rs, crates/lw-sense/src/link/**, crates/lw-run/src/hot_add.rs, crates/lw-run/src/hot_add_tests.rs, tasks/done/0471-ignore-usb-tether.md, CHANGELOG.md

## How to check

Full CI on the CI host; a fake sysfs table with `usb0` (rndis_host) is skipped, and the same with config listing it is measured.


## Result

The rule lives in one place: `link::list_candidates_in` (`crates/lw-sense/src/link/tether.rs`).
Auto mode (`resolve_ifaces_in`) and hot-add (`rescan`) both read that list. The config path
(`cfg.interfaces`) does not use it, so a listed interface is measured.

State table (driver from `device/driver`; tests in `link/tether.rs`, `hot_add_tests.rs`):

| Driver / case | Name | Result | Why |
|---|---|---|---|
| `rndis_host` | `usb0` | skipped | Android RNDIS tethering |
| `ipheth` | `eth1` | skipped | iPhone tethering; the name looks like a NIC |
| `cdc_ether` | `usb1` | skipped | CDC gadget link |
| `cdc_ncm` | `enp0s20u1` | skipped | CDC gadget link |
| `r8152` | `usb0` | kept | the driver decides: a dongle with a `usb*` name is a path |
| `r8152`, `ax88179_178a`, `asix` | `enx...`, `eth2` | kept | USB Ethernet dongle or dock |
| `e1000e` (PCI) | `eth0` | kept | normal NIC |
| no `device/driver` link | `usb2` | kept | unknown is measured, not hidden |
| `qmi_wwan` | `wwan0` | kept | a modem is not tethering; unchanged |

`cdc_ether` and `cdc_ncm`: phones use them, and some docks use them too (a dock chip in CDC mode).
We take the phone side, as the owner decided: a tether measured as the home path gives a wrong
verdict, and a skipped dock costs one config line. The info line names the interface and says
how to list it under `[[interfaces]]`. It comes once per interface name and process.
- Surface (review r1 f3): `lw-check/src/web_access.rs:121` reads `list_candidates()`, so a tethering address is no longer offered as a web UI address. This is correct: a phone network is not the home LAN.
- Follow-up: task 0473 (MAC check for `cdc_*`, skipped links listed in `check`).
