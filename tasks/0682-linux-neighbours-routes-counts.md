---
id: 0682
title: "Linux: neighbour table, routes and address facts as counts"
status: todo
priority: p1
size: m
depends: 0667, 0670, 0671, 0692
branch:
---

## Why

Owner 2026-12-22: collect all data that each platform can give; the analysis comes later.
A full neighbour table or two equal default routes look like a network fault. `check` shows some of these values, but a session does not store them.
Specification: [docs/design/collection-inventory.md](../docs/design/collection-inventory.md), rows V1 to V8.

## Done when

- [ ] V1: count of entries for each state, path and family. V2: failed searches, thrown packets, table full, entries and limit.
- [ ] V3 to V5: count of default routes, two with the lowest metric, count of policy rules, `rp_filter`, `ip_forward`. Stored at the start and on a change.
- [ ] V6 to V8: kind of the own MAC, lease options as "present" and counts, operating state, count of virtual interfaces for each kind.
- [ ] No address, MAC, domain or interface name of another device or VPN is in the record. One test for each. The list of devices is task 0690, not this one.
- [ ] Each value has three states: value, missing, not read (`reader_state` of 0667). A 0 or an unchanged counter is left out; the first record of a run has it.
- [ ] No line of the systemd unit blocks a reader (read section 3.0 of the inventory and `deploy/linkwatch.service`), or it gives `reader_state` with the reason. The run inside the unit is in 0755.
- [ ] Collect only: no finding, no verdict, no web UI work. No golden file changes.
- [ ] The brief has the context list of `docs/process/coordinator.md`.
- [ ] A guest sees no new address, name or raw total (test).
- [ ] 0763 is done: the pack for `isp` and `landlord` is `strict`. A new address or name of this task is hidden at `strict` and has a test (owner, 2026-12-25).

## How to check

The tests, each red without the change; the checks of AGENTS.md "Verifying". `--no-default-features` still passes. Bindings are generated. The report has the measured time of each new read and the bytes per day of one real hour.

Files you own: new `crates/lw-sense/src/neigh_counts.rs`, new `crates/lw-sense/src/route_facts.rs`, `crates/lw-sense/src/lease.rs`, `crates/lw-sense/src/lib.rs`, `crates/lw-check/src/host.rs` (it uses the same readers), new `crates/lw-run/src/net_facts_task.rs`, `crates/lw-run/src/lib.rs`, new `crates/lw-model/src/model/net_facts.rs`, `crates/lw-model/src/model.rs`, `crates/lw-model/src/model/event_kind.rs` (one event kind), `crates/lw-store/src/evidence/redact.rs`, `crates/lw-store/src/evidence/redact/**`, `crates/lw-web/src/api/guest_view.rs`, `crates/lw-web/src/api/guest_view/**`, `crates/lw-web/src/api/tests/guest_view.rs`, `testdata/compat/session-fields.txt`, `src/web/ui/src/api/**` (generated), `CHANGELOG.md`, `tasks/0682-*.md`
