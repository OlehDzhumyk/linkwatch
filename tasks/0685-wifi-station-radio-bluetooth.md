---
id: 0685
title: "Linux Wi-Fi: frames sent and received, received rate, airtime, radio rules, Bluetooth count"
status: done
priority: p1
size: m
depends: 0649, 0667
branch: t3/task-0685
---

## Why

Owner 2026-12-22: collect all data that each platform can give; the analysis comes later.
`tx_retries` has no count of sent frames. The kernel sends this count in the answer that linkwatch reads today, and linkwatch drops it.
Specification: [docs/design/collection-inventory.md](../docs/design/collection-inventory.md), rows V30 to V40.

## Done when

- [x] V30 to V36: from the station and survey answers of today, with no new request. A field that the driver does not fill is "missing".
- V37 to V40 moved to 0847.
- [x] The test input for V30 to V36 is an answer built from the kernel format (`nl80211.h`), with the driver differences named. The recorded answer of a real driver is a box of 0847.
- Moved to 0847 (decision of the coordinator, 2026-12-25): Each value has three states: value, missing, not read (`reader_state` of 0667). A 0 or an unchanged counter is left out; the first record of a run has it.
  Open: value, missing and not read are there. A 0 or an unchanged counter is stored (coordinator decision (b) in the brief).
- [x] Each reader works inside the systemd unit (section 3.0 of the inventory), or gives `reader_state` with the reason.
- [x] Collect only: no finding, no verdict, no web UI work. No golden file changes.
- [x] The brief has the context list of `docs/process/coordinator.md`.
- [x] A guest sees no new address, name or raw total (test).
- Moved to 0847 (decision of the coordinator, 2026-12-25): From 0653, own commit: L4 of `docs/design/platform-maximum.md` (section 3), the second signal value, from the same station answer. A constant or absent value is "missing".
  Open: both values are stored, an absent one and a 0 are "missing". One reading cannot show a constant value: the analysis must compare the stored series.

## How to check

The tests, each red without the change; the checks of AGENTS.md "Verifying". `--no-default-features` still passes. Bindings are generated. The report has the measured time of each new read and the bytes per day of one real hour.

Files you own: `crates/lw-sense/src/wifi/mod.rs`, `crates/lw-sense/src/wifi/rate_info.rs`, `crates/lw-sense/src/wifi/rate_info_tests.rs`, `crates/lw-sense/src/wifi/nl80211.rs`, `crates/lw-sense/src/wifi/mlme.rs`, `crates/lw-sense/src/wifi/station.rs`, `crates/lw-sense/src/wifi/tests.rs`, `crates/lw-sense/src/wifi/netlink/socket.rs`, `crates/lw-sense/src/wifi/netlink/socket_other.rs`, new `crates/lw-sense/src/wifi/radio_facts.rs`, new `crates/lw-sense/src/bluetooth.rs`, `crates/lw-sense/src/lib.rs`, `crates/lw-run/src/wifi_tasks.rs`, `crates/lw-model/src/model/wifi.rs`, new `crates/lw-model/src/model/radio_facts.rs`, `crates/lw-model/src/model.rs`, `crates/lw-model/src/model/event_kind.rs` (one event kind), `crates/lw-store/src/evidence/redact.rs`, `crates/lw-store/src/evidence/redact/**`, `crates/lw-store/src/evidence/redact_tests.rs`, `crates/lw-web/src/api/guest_view.rs`, `crates/lw-web/src/api/guest_view/**`, `crates/lw-web/src/api/tests/guest_view.rs`, `crates/lw-store/src/compat_tests.rs`, `testdata/compat/session-fields.txt`, `testdata/compat/api-fields.txt`, `src/web/ui/src/api/**` (generated), `src/web/ui/dist/**` (generated), `docs/CONTRACTS.md`, `CHANGELOG.md`, `tasks/0685-*.md`
