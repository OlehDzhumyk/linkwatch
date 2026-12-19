---
id: 0541
title: Measurement honesty: "not measured" is not "failed"; own speed-test load; one-sample findings
status: todo
priority: p1
size: m
depends:
branch:
---

## Why

Audit 2026-12 (Opus and neon agree): the report blames the line, router or ISP when the data is
missing or the cause is own load. Reports go to the landlord and the ISP. Evidence: `.git/handover/audit-2026-12/out-opus-quality.raw` (findings 1, 2, 6, 7, 10) and `out-neon-quality.md` (f1 to f8, f12).

## Done when

- [ ] A speed test on one path counts as own load on every path that shares the WAN (`crates/lw-run/src/tick/paths.rs:27`, `crates/lw-core/src/analyze/attribution/candidates.rs:49`; rule A15 in `docs/INCIDENT-ATTRIBUTION.md`). Resolve it in the analyzer from the `speed` stream and a shared-gateway check. Task 0354 yields to A15. Test: a Wi-Fi speed test and an eth0 drop give a load incident, not a network incident.
- [ ] A tick that sent no probe stores `net.of = 0`, not the target count (`crates/lw-run/src/tick.rs:301-323`). Live status, live minutes and disk minutes show "not measured". Test: a no-link tick adds nothing to `net_fail`.
- [ ] `LossWindow` does not count `gw: None` as a gateway loss (`crates/lw-core/src/classify/loss_window.rs:52`).
- [ ] An unverifiable NTP state is not `clock_synced: Some(true)` (`crates/lw-sense/src/host.rs:116-123`). An unread power-save state gives no `PowerSaveOff` ruled-out item (`crates/lw-support-report/src/facts.rs:186-188`). Missing survey RX/TX is `None`, not 0.0 % (`crates/lw-sense/src/wifi/mod.rs:351-352`). `ipv6::state6` with no `gw6` is not `LanDown` (`crates/lw-run/src/tick/ipv6.rs:88-99`).
- [ ] `NewUptime` is the WAN connection uptime. A reset gives "WAN reconnected", with lower confidence, not "router rebooted" (`crates/lw-router/src/lib.rs:212-219`, `crates/lw-core/src/analyze/attribution/network.rs:73,86-90`). Test: `a_wan_uptime_reset_is_not_a_router_reboot`.
- [ ] A speed test with `err` is not in the median (`crates/lw-core/src/analyze/ingest.rs:94`). The evening congestion finding needs at least 4 evening tests on at least 3 days; the finding ignores Wi-Fi tests (`crates/lw-core/src/pack_rules/evening.rs:14-50`, `detect.rs:193-202`). Test: one evening sample gives no finding.
- [ ] Every changed golden file has one explained entry in the commit. Each change is an intended behaviour change.

## How to check

Full CI on the CI host. Local Docker `scripts/verify-changed.sh` (verdict rule change).
