---
id: 0286
title: W4: driver reset, roam, connect and channel change carry the time they happened, not the poll time
status: blocked
priority: p1
size: m
depends:
branch: t3/implement-task-0286-on-base
---

## Why

Audit [docs/audit/collector-analyzer-2026-12.md](../docs/audit/collector-analyzer-2026-12.md), F4.

- `crates/lw-sense/src/host.rs:414-425`: `DriverReset` is found when the ifindex differs at a host
  poll (`host_s` 30 s default). The event time is the poll time. The analyzer applies the strong
  cause only when the offset to the episode start is ≤ `DRIVER_RESET_MAX_OFFSET_S` = 5 s
  (`attribution/limits.rs:27`, `stages/facts.rs:97`). Most real resets miss it; the network is
  blamed.
- `crates/lw-run/src/wifi_tasks.rs:42-51`: `Roam`, `Reconnect`, `ChannelChange` come from the
  station poll (`wifi_s` 30 s). Windows: roam −10/+5 s, channel −15/+5 s (`stages/windows.rs`).
- `crates/lw-sense/src/wifi/mod.rs:208-238`: the MLME listener parses disconnect and channel
  switch, not `NL80211_CMD_ROAM` or `NL80211_CMD_CONNECT`.

Fix shape: (1) the tick already reads every interface each second; detect the ifindex change
there (one sysfs read per tick, or the netlink link state) and emit `DriverReset` with the tick
time. (2) Add `CMD_ROAM` and `CMD_CONNECT` to the MLME parser and emit `Roam` and `Reconnect` from
the listener at once; the station poll keeps its role as a fallback and must not emit a second
event for the same change. (3) Where only a poll can see a change, the event carries the window
`(last poll, this poll)`, and the analyzer matches the window, not one instant. Task 0220 comes
after this task and uses the same rule. `wifi/mod.rs` is in the size baseline: put new
parser code in a new file.

Model: Opus (netlink, timing rules, observer blame). Kind: behaviour change.

## Synthetic reproduction

Wi-Fi `wlo1` and Ethernet `eth0`. Host poll at t=0 and t=30 s. The Wi-Fi driver resets at
t=11 s (ifindex 3 → 7); Wi-Fi fails from t=12 s to t=18 s; Ethernet stays fine; gateway
192.0.2.1. Today: `HostAlert driver_reset` at t=30 s, offset 18 s > 5 s, finding `network`.
Wanted: the event at t=11 s (±1 s), finding `observer_confirmed`. Roam row: roam at t=11 s,
outage t=11–14 s, station poll at t=30 s: today `roam_near` false; wanted true.

## Done when

- [x] `DriverReset` from an ifindex change has the tick time; the row above fails on master.
- [x] MLME `CMD_ROAM` and `CMD_CONNECT` are parsed (parser test with a synthetic message) and emitted once.
- [x] No duplicate `Roam` from listener and poll (test).
- [ ] FAILURE-SCENARIOS and HOST-ISOLATION-SCENARIOS rows updated; golden diffs explained; CHANGELOG.
- [ ] Owned files: crates/lw-sense/src/host.rs, crates/lw-sense/src/wifi/**, crates/lw-sense/src/link.rs, crates/lw-run/src/tick.rs, crates/lw-run/src/wifi_tasks.rs, crates/lw-run/src/observer.rs, crates/lw-core/src/analyze/stages/facts.rs, crates/lw-core/src/analyze/stages/windows.rs, docs/FAILURE-SCENARIOS.md, docs/HOST-ISOLATION-SCENARIOS.md, testdata/golden/**, CHANGELOG.md, tasks/0286-*.md

## How to check

`TARGET_VOLUME=lw-target-0286 scripts/ci.sh --docker`. A real roam or reset is checked by the
owner on the device (task 0248); not on `ssh lab` without the owner.

## Blocked (2026-12-06)

Fix shape (3), the poll window, is not done. The window needs an optional field on `Roam`,
`Reconnect` and `ChannelChange` (`lw-model`). The variants are built or matched without `..` in
files outside this task: `crates/lw-core/src/analyze/stages/context.rs` (2 patterns),
`crates/lw-web/src/demo.rs`, and tests in `crates/lw-core/src/analyze/` (`attribution_tests.rs`,
`ingest/tests.rs`, `stages/context_tests.rs`, `tests/host_and_router.rs`) and
`crates/lw-session/src/` (`live_tests.rs`, `analysis_tests/perf_tests.rs`). The roam row
(poll at 30 s only) waits for that. With the listener (fix shape 2), a roam that the kernel
reports already has its exact time.

