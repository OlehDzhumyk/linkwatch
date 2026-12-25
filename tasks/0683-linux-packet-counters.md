---
id: 0683
title: "Linux: packet counters of the host (IP, ICMP, UDP, TCP), and packets that our own probes lost"
status: blocked
priority: p1
size: m
depends: 0677
branch: t3/task-0683
---

## Why

Owner 2026-12-22: collect all data that each platform can give; the analysis comes later.
`tcp_retrans` has no count of sent segments, so nobody can calculate a share later. And a probe that this host lost looks like a loss of the network.
Specification: [docs/design/collection-inventory.md](../docs/design/collection-inventory.md), rows V10 to V19.

## Done when

- [ ] V10 to V14: the named counters of `/proc/net/snmp` and `/proc/net/netstat`. The first file is read one time for all readers.
  Open: the ICMP type "parameter problem", received and sent (V11). The spelling check refuses its two kernel names; two lines in `_typos.toml` need a yes of the owner. The rest is done.
- [x] V15 and V16: sockets and the connection table, each 60 s. V18: the TCP settings, one time per run. V19: packets sent, multicast, groups as a count.
- V17 moved to 0844 (own task: it is the only item in the probe files).
- [x] No group address and no address of a connection is in the record.
- [x] Each value has three states: value, missing, not read (`reader_state` of 0667). A 0 or an unchanged counter is left out; the first record of a run has it.
- [x] Each reader works inside the systemd unit (section 3.0 of the inventory), or gives `reader_state` with the reason.
- [x] Collect only: no finding, no verdict, no web UI work. No golden file changes.
- [x] The brief has the context list of `docs/process/coordinator.md`.
- [x] A guest sees no new address, name or raw total (test).

## How to check

The tests, each red without the change; the checks of AGENTS.md "Verifying". `--no-default-features` still passes. Bindings are generated. The report has the measured time of each new read and the bytes per day of one real hour.

Files you own: `crates/lw-sense/src/run_counters.rs`, `crates/lw-sense/src/run_counters/**`, new `crates/lw-sense/src/run_counters/transport.rs`, new `crates/lw-sense/src/probe/own_drops.rs`, `crates/lw-sense/src/probe/mod.rs`, `crates/lw-sense/src/probe/echo.rs`, `crates/lw-sense/src/probe/dns.rs`, `crates/lw-sense/src/probe/dns6.rs`, `crates/lw-run/src/counters_task.rs`, `crates/lw-run/src/tick.rs` (only the call; it must not grow), new `crates/lw-model/src/model/transport_counters.rs`, `crates/lw-model/src/model/run_counters.rs`, `crates/lw-session/src/lib.rs` (one struct literal), `crates/lw-model/src/model.rs`, `crates/lw-model/src/model/event_kind.rs` (exports only), `crates/lw-store/src/evidence/redact.rs`, `crates/lw-store/src/evidence/redact/**`, `crates/lw-store/src/evidence/redact_tests.rs`, `crates/lw-web/src/api/guest_view.rs`, `crates/lw-web/src/api/guest_view/**`, `crates/lw-web/src/api/tests/guest_view.rs`, `crates/lw-store/src/compat_tests.rs`, `testdata/compat/session-fields.txt`, `testdata/compat/api-fields.txt`, `src/web/ui/src/api/**` (generated), `src/web/ui/dist/**` (generated), `docs/CONTRACTS.md`, `CHANGELOG.md`, `tasks/0683-*.md`
