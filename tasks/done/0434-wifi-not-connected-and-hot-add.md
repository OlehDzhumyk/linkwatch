---
id: 0434
title: Wi-Fi path not connected: check and web UI show the OS step; the run adds an interface that appears later
status: done
priority: p1
size: m
depends: 0421, 0419
branch: t3/w55-0434
---

## Why

Design: [docs/design/EVIDENCE-AND-CANARY.md](../../docs/design/EVIDENCE-AND-CANARY.md), section 3.1, gap G17. Owner 2026-12-08: linkwatch never handles the Wi-Fi
password; the OS joins the network. Cases: Ethernet-only install, headless board, Wi-Fi added later.
Today `check` gives only `WARN wifi <name>` with the raw error and "Wi-Fi statistics will be
missing" (`crates/lw-check/src/preflight_wifi.rs:10-35`). The run resolves the interfaces once
at start (`crates/lw-run/src/lib.rs:168-174`, `:209`): an interface that appears after the start
is not picked up until a restart. Model: Opus (changes the interface list of the run). Kind: feature.

## Done when

- [x] `check` gives `WARN wifi path not connected` (readiness code `wifi_not_connected`, caveat: one path only) with the OS step as the fix: `nmcli device wifi connect "<network>" --ask` and a netplan `wifis:` example; placeholders only, no real network name.
- [x] The web UI first-run card (0419) shows the same item and steps, EN and UK.
- [x] Auto mode: the run adds a new physical interface that appears later (from the link-new events of 0421, or a 10 s rescan of `/sys/class/net`), with no restart and no config edit; a `link_change` event records it.
- [x] Check and the web UI label a path that never had a link as "not connected" (a label only; the availability rule stays with 0261 item 3).
- [x] Hard case: a host whose only adapter is plugged in later. Today the run stops with an empty auto list (`crates/lw-run/src/lib.rs:210`), and `Restart=always` makes a restart loop. New: the run starts with zero paths, records that it waits, and adds the path when it appears; `check` gives a clear item "no network interface to monitor yet" with the next step.
- [x] linkwatch stores, logs and prints no Wi-Fi password and asks for none.
- [x] Test that fails on master: with a fake `/sys/class/net` and zero interfaces at start, the run keeps going, and an interface that appears 30 s later is probed without a restart; a Wi-Fi interface that is not joined gives the `wifi_not_connected` check item with the nmcli step.
- [x] This task changes `crates/lw-run/src/lib.rs` beyond appending; no other task owns that file while it runs (design 4.1).
- [x] Web UI chain (design 4.1): not parallel with another UI task; `npm ci --ignore-scripts && npm run check && npm run build`, commit `dist`.
- [x] Shared files are append-only: add lines, never change or move other lines (design 4.1): `crates/lw-sense/src/lib.rs`, `crates/lw-model/src/model.rs`, `crates/lw-model/src/model/observer_samples.rs`, `crates/lw-run/src/lib.rs`, `crates/lw-config/src/config.rs`, `src/cli/mod.rs`, `crates/lw-core/src/verdict/mod.rs`, `crates/lw-core/src/lib.rs`, `crates/lw-check/src/lib.rs`, `crates/lw-config/src/lib.rs`, `crates/lw-store/src/lib.rs`, `crates/lw-session/src/lib.rs`, `testdata/compat/session-fields.txt`, `CHANGELOG.md`, `src/web/ui/src/api/**`. In `crates/lw-model/src/model.rs` the append points are one `mod`, one `pub use`, and new variants last in `enum EventKind`. Merge order by task id; the later branch rebases and resolves only added lines.
- [x] Owned files: crates/lw-run/src/lib.rs, crates/lw-run/src/hot_add.rs, crates/lw-sense/src/link.rs, crates/lw-check/src/preflight_wifi.rs, crates/lw-check/src/readiness.rs, docs/ADVISOR.md, docs/INSTALL.md, crates/lw-web/src/**, src/web/ui/**, tasks/done/0434-*.md, crates/lw-sense/src/lib.rs, crates/lw-model/src/model.rs, crates/lw-model/src/model/observer_samples.rs, crates/lw-config/src/config.rs, testdata/compat/session-fields.txt, CHANGELOG.md, src/web/ui/src/api/**, src/cli/mod.rs, crates/lw-core/src/verdict/mod.rs, crates/lw-core/src/lib.rs, crates/lw-check/src/lib.rs, crates/lw-config/src/lib.rs, crates/lw-store/src/lib.rs, crates/lw-session/src/lib.rs

## How to check

Full CI on the CI host; UI check and build.

## State table (worker, before code)

Auto mode = no `[[interfaces]]` in the config. The rescan reads `/sys/class/net` every 10 s and
uses the same filter as the start (`link::list_candidates`: a `device` link, no virtual name).
The path list only grows; a name is never added twice.

| Case | Start | Event | Run does | Check / UI says |
|---|---|---|---|---|
| Only adapter plugged in after start | zero paths | rescan finds `eth1` | runs on, writes a `note` "waits"; adds `eth1`, one `link_change`; the next tick probes it and it reaches the verdict | check: `no_iface_yet` "no network interface to monitor yet" |
| Wi-Fi present but never joined | `wlan0` is a path (has `device`) | none | probes it every tick (link down), as today | `wifi_not_connected` with the nmcli and netplan steps; UI label "not connected" |
| Interface appears, goes away, comes back | `eth1` added | dir gone, then back | one path; gone = link not present (as E6); back = same path; no second `link_change` from hot add | as today |
| Two interfaces in one rescan | zero paths | `eth1`, `wlan1` together | both added (sorted), two `link_change` | — |
| Rename (E6) during the run | `eth1` | renamed to `enx…` | the new name is a new path; the old one stays, not present | — |
| Link-new event and rescan see the same interface | — | both | only the rescan adds (link-new is not used); `add` is idempotent, so a second source can never make a duplicate | — |
| Explicit mode (`[[interfaces]]`) | config list | any new interface | not added (no rescan task) | as today |

## Follow-ups

- Readiness rule for `wifi_not_connected`: `crates/lw-config/src/config/risks.rs` (not in this
  task's files) needs one appended `Rule` (caveat, "the Wi-Fi path"), then a row in
  docs/ADVISOR.md. Until then the item is a `WARN` check line (CLI and the web card "lines"), not
  a readiness item.
- A hot-added path gets only the tick and the live row (decision 2026-12-09). Wi-Fi stats
  (station poll, scan, MLME events), rtnl, counters, lease and sentinels keep the list of the
  session start; they adopt it at the next session.
- The run uses only the rescan; the link-new events of 0421 are not a second source yet.
- `check` labels "not connected" only for Wi-Fi (`wifi_not_connected`); an Ethernet port with no
  carrier keeps its line in `preflight_net.rs` (not in this task's files).
