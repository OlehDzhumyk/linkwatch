---
id: 0686
title: "Linux: error kinds of the cable, sleep and speed of the bus, temperature of each adapter"
status: todo
priority: p1
size: m
depends: 0762, 0684
branch:
---

## Why

Owner 2026-12-22: collect all data that each platform can give; the analysis comes later.
Only the highest temperature of all chips is stored today, so a hot adapter is hidden behind a hot CPU. An adapter that sleeps looks like a slow network.
Specification: [docs/design/collection-inventory.md](../docs/design/collection-inventory.md), rows V9, V41 to V49, V56 and V57. Step E3 of 0221 is task 0762 (the shared netlink socket).

## Done when

- [ ] V9, V41, V42: count of "link off" and the error kinds of the cable. `rx_frame_errors` is stored now; this replaces the refusal in `docs/design/ethernet-telemetry.md`.
- [ ] V48: temperature of each measured adapter. V49: highest step of the cooling devices. V46: battery level.
- [ ] V47, V56: sleep state and time asleep, ASPM rule, speed and width of the PCIe line, speed and version of USB.
- [ ] V43, V44: link state and interrupt moderation over the netlink socket of 0762.
- [ ] V45 and V57: one step each. V45 starts with a measurement: the time of one read on Wi-Fi and cable. Above 1 ms it runs only at the levels `diagnose` and `deep`. V57 does not read the page with the serial number.
- [ ] Each value has three states: value, missing, not read (`reader_state` of 0667). A 0 or an unchanged counter is left out; the first record of a run has it.
- [ ] No line of the systemd unit blocks a reader (read section 3.0 of the inventory and `deploy/linkwatch.service`), or it gives `reader_state` with the reason. The run inside the unit is in 0755.
- [ ] Collect only: no finding, no verdict, no web UI work. No golden file changes.
- [ ] The brief has the context list of `docs/process/coordinator.md`.
- [ ] V27, second half: version of the adapter firmware (`ETHTOOL_GDRVINFO`, no right needed), in `adapters` of `meta.json` (docs/design/collection-inventory.md).
- [ ] A guest sees no new address, name or raw total (test).
- [ ] From 0653, one branch each: L5 (USB power faults) and L6 (pause frames of the cable) of `docs/design/platform-maximum.md`, section 3. A constant or absent value is "missing".

## How to check

The tests, each red without the change; the checks of AGENTS.md "Verifying". `--no-default-features` still passes. Bindings are generated. The report has the measured time of each new read and the bytes per day of one real hour.

Files you own: `crates/lw-sense/src/run_counters/link.rs`, new `crates/lw-sense/src/bus_power.rs`, new `crates/lw-sense/src/adapter_heat.rs`, new `crates/lw-sense/src/driver_counters.rs`, `crates/lw-sense/src/genl/**`, `crates/lw-sense/src/sentinels/power.rs`, `crates/lw-sense/src/lib.rs`, `crates/lw-check/src/host.rs` (it uses the same readers), `crates/lw-run/src/counters_task.rs`, new `crates/lw-model/src/model/adapter_facts.rs`, `crates/lw-model/src/model/run_counters.rs`, `docs/design/ethernet-telemetry.md`, `crates/lw-model/src/model.rs`, `crates/lw-model/src/model/event_kind.rs` (one event kind), `crates/lw-store/src/evidence/redact.rs`, `crates/lw-store/src/evidence/redact/**`, `crates/lw-web/src/api/guest_view.rs`, `crates/lw-web/src/api/guest_view/**`, `crates/lw-web/src/api/tests/guest_view.rs`, `testdata/compat/session-fields.txt`, `src/web/ui/src/api/**` (generated), `CHANGELOG.md`, `tasks/0686-*.md`
