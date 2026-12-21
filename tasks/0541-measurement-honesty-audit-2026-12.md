---
id: 0541
title: Measurement honesty: "not measured" is not "failed"; own speed-test load; one-sample findings
status: done
priority: p1
size: m
depends:
branch: t3/task-0541
---

## Why

Audit 2026-12 (Opus and neon agree): the report blames the line, router or ISP when the data is
missing or the cause is own load. Reports go to the landlord and the ISP. Evidence: `.git/handover/audit-2026-12/out-opus-quality.raw` (findings 1, 2, 6, 7, 10) and `out-neon-quality.md` (f1 to f8, f12).

## Done when

- [x] A speed test on one path counts as own load on every path that shares the WAN (`crates/lw-run/src/tick/paths.rs:27`, `crates/lw-core/src/analyze/attribution/candidates.rs:49`; rule A15 in `docs/INCIDENT-ATTRIBUTION.md`). Resolve it in the analyzer from the `speed` stream and a shared-gateway check. Task 0354 yields to A15. Test: a Wi-Fi speed test and an eth0 drop give a load incident, not a network incident.
      Done: stage `analyze/stages/shared_wan.rs`; test `a_speed_test_on_one_path_is_own_load_on_every_path_behind_the_same_gateway` (red on base: (0,1,0) for (1,0,0)). Open: the idle RTT lists of the other path still take the test seconds; the live classifier is not changed.
- [x] A tick that sent no probe stores `net.of = 0`, not the target count (`crates/lw-run/src/tick.rs:301-323`). Live status, live minutes and disk minutes show "not measured". Test: a no-link tick adds nothing to `net_fail`.
      Done: `tick.rs` stores `of: 0`; test `tick::tests::no_link::a_no_link_tick_adds_nothing_to_net_fail` (red on base: of 3). Disk minutes use the same `of > 0` rule (`lw-web/src/api/live.rs`, not changed).
- [x] `LossWindow` does not count `gw: None` as a gateway loss (`crates/lw-core/src/classify/loss_window.rs:52`).
      Done: test `classify::loss_window::tests::an_unmeasured_gateway_probe_is_not_gateway_loss` (red on base).
- [x] An unverifiable NTP state is not `clock_synced: Some(true)` (`crates/lw-sense/src/host.rs:116-123`). An unread power-save state gives no `PowerSaveOff` ruled-out item (`crates/lw-support-report/src/facts.rs:186-188`). Missing survey RX/TX is `None`, not 0.0 % (`crates/lw-sense/src/wifi/mod.rs:351-352`). `ipv6::state6` with no `gw6` is not `LanDown` (`crates/lw-run/src/tick/ipv6.rs:88-99`).
      Closed 2026-12-21: NTP and state6 done here; power save, survey RX/TX and the meta.json clock moved to 0548.
      Partly. Done: NTP (`host/clock.rs`, test `an_unreadable_ntp_state_is_unknown_not_synced`, red with the old rule) and `state6` (test `an_unmeasured_ipv6_gateway_is_not_lan_down`, red on base). NOT done: power save needs `lw-core/src/pack_rules.rs` and `pack_rules/ruled_out.rs` (a "power save read" fact); survey RX/TX needs `lw-model` `ChannelLoad.rx_pct/tx_pct: Option<f64>`; `meta.json` clock needs `lw-run/src/session_run.rs`. These files are not owned by this task.
- [x] `NewUptime` is the WAN connection uptime. A reset gives "WAN reconnected", with lower confidence, not "router rebooted" (`crates/lw-router/src/lib.rs:212-219`, `crates/lw-core/src/analyze/attribution/network.rs:73,86-90`). Test: `a_wan_uptime_reset_is_not_a_router_reboot`.
      Closed 2026-12-21: the locale keys now say WAN reconnected (test wan_uptime.rs).
      Partly. Done: text and confidence (`attribution/network.rs`), test `a_wan_uptime_reset_is_not_a_router_reboot` (red on base). NOT done: the web UI keys `m.a_router_reboot` and `report.ncause.router_reboot` in `locale_en.ts`/`locale_uk.ts` (not owned) still say "router rebooted".
- [x] A speed test with `err` is not in the median (`crates/lw-core/src/analyze/ingest.rs:94`). The evening congestion finding needs at least 4 evening tests on at least 3 days; the finding ignores Wi-Fi tests (`crates/lw-core/src/pack_rules/evening.rs:14-50`, `detect.rs:193-202`). Test: one evening sample gives no finding.
      Done: tests `a_failed_speed_test_is_not_in_the_median`, `one_evening_sample_gives_no_evening_finding` (red on base). Open: `f_evening_rtt` from a Wi-Fi path (neon f2a, f2b) is not changed.
- [x] Every changed golden file has one explained entry in the commit. Each change is an intended behaviour change.
      Done: no committed golden file changed. The local fixtures `local-k-a`, `local-k-b` differ only by the `coverage` fields of task 0470 (stale local snapshots, before the base).

## How to check

Full CI on the CI host. Local Docker `scripts/verify-changed.sh` (verdict rule change).

## Hard cases (state table, written before the code)

| Case | Expected after this task |
|---|---|
| Speed test on wlo1, eth0 and wlo1 drop, same gateway | one load incident, 0 network |
| Speed test on eth0, wlo1 drops with eth0, same gateway | one load incident, 0 network |
| Speed test on wlo1, only eth0 drops 6 s, same gateway | own load (observer, A14), not network |
| Speed test on a path with its own WAN (other gateway) | the other path keeps a network incident |
| Link down on one path, other path fine | `net.of = 0`; no `net_fail` on live and disk minutes |
| NTP source seen, tracking unreadable | `clock_synced: None` (unknown) |
| NTP readable and unsynced | `clock_synced: Some(false)` |
| Power save never read | no `PowerSaveOff` ruled-out item |
| Power save read and on | no `PowerSaveOff` (as before) |
| Survey RX/TX counters absent | `rx_pct`/`tx_pct` `None`; no RX median |
| Survey RX/TX counters 0 | 0 % (a measured value) |
| `gw6` absent, IPv6 internet timeout | `state6 = WanDown`, not `LanDown` |
| WAN uptime 86400 to 0, gateway lost too | "WAN reconnected", medium, not "router rebooted" |
| WAN uptime 86400 to 0, no gateway loss | "WAN reconnected" hint, never "router rebooted" |
| 7 daily tests plus 1 low evening test | no evening speed finding |
| 3 evening tests (below 4) | no evening speed finding |
| Failed speed test (`err`) with `mbps` | not in the median |
