---
id: 0673
title: "Wi-Fi: failed connections with their code, channel switch, details of the scan"
status: todo
priority: p1
size: m
depends: 0685, 0763
branch:
---

## Why

The kernel says why an access point refused this device. linkwatch drops the message.
Specification: [docs/design/lan-and-web-collection.md](../docs/design/lan-and-web-collection.md), rows D1 to D6.

## Done when

- [ ] Event `connect_failed`: IEEE status code, `timed_out`, step (`authenticate`, `associate`, `connect`), and `same_ap`. No BSSID and no SSID. At most 60 events, then 1 per 10 s with a count.
- [ ] An association after a poll that saw "not connected" gives an event (D2).
- [ ] The channel switch has the new width, and an event for the start notice (D3).
- [ ] Two bits for the radio rules: "world domain" and "the access point names another country" (D4). The country is in no record, log line or bundle.
- [ ] `ScanBss` has the optional values of D5. The station record has the centre frequency and the transmit power on a change (D6).
- [ ] A value that the driver does not give is absent. A cable gives `reader_state` `not_here`.
- [ ] Parser tests with made-up bytes: a cut element, an unknown element, two country elements.
- [ ] Collect only: no finding, no verdict, no web UI work. No golden file changes.
- [ ] The brief has the context list of `docs/process/coordinator.md`; the row of this task in section 5 of the specification is the start.
- [ ] A guest sees no new address, name or raw total (test).
- [ ] 0763 is done: the pack for `isp` and `landlord` is `strict`. A new address or name of this task is hidden at `strict` and has a test (owner, 2026-12-25).

## How to check

The tests, each red without the change; the checks of AGENTS.md "Verifying". `--no-default-features` still passes. Bindings are generated.

Files you own: `crates/lw-sense/src/wifi/{mlme,station,mod,ies,nl80211}.rs`, new `crates/lw-sense/src/wifi/ies_more.rs`, `crates/lw-run/src/wifi_tasks.rs`, `crates/lw-model/src/model/wifi.rs`, `crates/lw-model/src/model.rs`, `crates/lw-model/src/model/event_kind.rs` (one event kind), `crates/lw-store/src/evidence/redact.rs`, `crates/lw-store/src/evidence/redact/**`, `crates/lw-web/src/api/guest_view.rs`, `crates/lw-web/src/api/guest_view/**`, `crates/lw-web/src/api/tests/guest_view.rs`, `testdata/compat/session-fields.txt`, `src/web/ui/src/api/**` (generated), `CHANGELOG.md`, `tasks/0673-*.md`
