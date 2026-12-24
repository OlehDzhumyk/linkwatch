---
id: 0685
title: "Linux Wi-Fi: frames sent and received, received rate, airtime, radio rules, Bluetooth count"
status: todo
priority: p1
size: m
depends: 0649, 0667
branch:
---

## Why

Owner 2026-12-22: collect all data that each platform can give; the analysis comes later.
`tx_retries` has no count of sent frames. The kernel sends this count in the answer that linkwatch reads today, and linkwatch drops it.
Specification: [docs/design/collection-inventory.md](../docs/design/collection-inventory.md), rows V30 to V40.

## Done when

- [ ] V30 to V36: from the station and survey answers of today, with no new request. A field that the driver does not fill is "missing".
- [ ] V37: a change of the country rules as cause and kind, without the country. V38 only on a channel change. V39: count and kind of other interfaces on this radio.
- [ ] V40: count of Bluetooth connections from `/sys/class/bluetooth`. No socket and no address. V40b (bytes) is not in this task: owner decision D3.
- [ ] One recorded answer of a real driver, without BSSID and MAC, is the test input for V30 to V36.
- [ ] Each value has three states: value, missing, not read (`reader_state` of 0667). A 0 or an unchanged counter is left out; the first record of a run has it.
- [ ] Each reader works inside the systemd unit (section 3.0 of the inventory), or gives `reader_state` with the reason.
- [ ] Collect only: no finding, no verdict, no web UI work. No golden file changes.
- [ ] The brief has the context list of `docs/process/coordinator.md`.
- [ ] A guest sees no new address, name or raw total (test).
- [ ] From 0653, own branch: L4 of `docs/design/platform-maximum.md` (section 3), the second signal value, from the same station answer. A constant or absent value is "missing".

## How to check

The tests, each red without the change; the checks of AGENTS.md "Verifying". `--no-default-features` still passes. Bindings are generated. The report has the measured time of each new read and the bytes per day of one real hour.

Files you own: `crates/lw-sense/src/wifi/mod.rs`, `crates/lw-sense/src/wifi/rate_info.rs`, `crates/lw-sense/src/wifi/rate_info_tests.rs`, `crates/lw-sense/src/wifi/nl80211.rs`, `crates/lw-sense/src/wifi/mlme.rs`, `crates/lw-sense/src/wifi/station.rs`, `crates/lw-sense/src/wifi/tests.rs`, `crates/lw-sense/src/wifi/netlink/socket.rs`, `crates/lw-sense/src/wifi/netlink/socket_other.rs`, new `crates/lw-sense/src/wifi/radio_facts.rs`, new `crates/lw-sense/src/bluetooth.rs`, `crates/lw-sense/src/lib.rs`, `crates/lw-run/src/wifi_tasks.rs`, `crates/lw-model/src/model/wifi.rs`, new `crates/lw-model/src/model/radio_facts.rs`, `crates/lw-model/src/model.rs`, `crates/lw-model/src/model/event_kind.rs` (one event kind), `crates/lw-store/src/evidence/redact.rs`, `crates/lw-store/src/evidence/redact/**`, `crates/lw-store/src/evidence/redact_tests.rs`, `crates/lw-web/src/api/guest_view.rs`, `crates/lw-web/src/api/guest_view/**`, `crates/lw-web/src/api/tests/guest_view.rs`, `crates/lw-store/src/compat_tests.rs`, `testdata/compat/session-fields.txt`, `testdata/compat/api-fields.txt`, `src/web/ui/src/api/**` (generated), `src/web/ui/dist/**` (generated), `docs/CONTRACTS.md`, `CHANGELOG.md`, `tasks/0685-*.md`
