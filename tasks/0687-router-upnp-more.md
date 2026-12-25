---
id: 0687
title: "Router over UPnP: second NAT, open ports, IPv6 firewall, restart number"
status: doing
priority: p2
size: s
depends: 0667
branch: t3/task-0687
---

## Why

Owner 2026-12-22: collect all data that each platform can give; the analysis comes later.
The router can say its outside address with no third party. A private class means a second NAT.
Specification: [docs/design/collection-inventory.md](../docs/design/collection-inventory.md), rows V50 to V54.

## Done when

- [ ] V50: event `public_addr` with the new source `upnp`: class and salted hash. The raw address is in no record, log or error text. One test for each.
- [ ] V51 to V53: NAT on, kind of connection, idle time, count of port rules (at most 64 requests, each hour), IPv6 firewall. No port, device or rule name.
- [ ] V54: the restart number of the SSDP answer. A router without it is "missing".
- [ ] A router that refuses an action is asked again only after the next start of the run. The answers obey the size and time limits of today.
- [ ] linkwatch never writes to the router: a test lists the actions that the code can send.
- [ ] Each value has three states: value, missing, not read (`reader_state` of 0667). A 0 or an unchanged counter is left out; the first record of a run has it.
- [ ] Each reader works inside the systemd unit (section 3.0 of the inventory), or gives `reader_state` with the reason.
- [ ] Collect only: no finding, no verdict, no web UI work. No golden file changes.
- [ ] The brief has the context list of `docs/process/coordinator.md`.
- [ ] A guest sees no new address, name or raw total (test).

## How to check

The tests, each red without the change; the checks of AGENTS.md "Verifying". `--no-default-features` still passes. Bindings are generated. The report has the measured time of each new read and the bytes per day of one real hour.

Files you own: `crates/lw-router/src/{lib,ssdp,types,tests}.rs`, new `crates/lw-router/src/wan_facts.rs`, `crates/lw-run/src/observer.rs`, `crates/lw-model/src/public_addr.rs`, new `crates/lw-model/src/model/router_facts.rs`, `crates/lw-model/src/model.rs`, `crates/lw-model/src/model/event_kind.rs` (one event kind), `crates/lw-store/src/evidence/redact.rs`, `crates/lw-store/src/evidence/redact/**`, `crates/lw-web/src/api/guest_view.rs`, `crates/lw-web/src/api/guest_view/**`, `crates/lw-web/src/api/tests/guest_view.rs`, `testdata/compat/session-fields.txt`, `src/web/ui/src/api/**` (generated), `CHANGELOG.md`, `tasks/0687-*.md`
