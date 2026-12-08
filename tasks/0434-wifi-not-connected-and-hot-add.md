---
id: 0434
title: Wi-Fi path not connected: check and web UI show the OS step; the run adds an interface that appears later
status: todo
priority: p1
size: m
depends: 0421, 0419
branch:
---

## Why

Design: [docs/design/EVIDENCE-AND-CANARY.md](../docs/design/EVIDENCE-AND-CANARY.md), section 3.1, gap G17. Owner 2026-12-08: linkwatch never handles the Wi-Fi
password; the OS joins the network. Cases: Ethernet-only install, headless board, Wi-Fi added later.
Today `check` gives only `WARN wifi <name>` with the raw error and "Wi-Fi statistics will be
missing" (`crates/lw-check/src/preflight_wifi.rs:10-35`). The run resolves the interfaces once
at start (`crates/lw-run/src/lib.rs:168-174`, `:209`): an interface that appears after the start
is not picked up until a restart. Model: Opus (changes the interface list of the run). Kind: feature.

## Done when

- [ ] `check` gives `WARN wifi path not connected` (readiness code `wifi_not_connected`, caveat: one path only) with the OS step as the fix: `nmcli device wifi connect "<network>" --ask` and a netplan `wifis:` example; placeholders only, no real network name.
- [ ] The web UI first-run card (0419) shows the same item and steps, EN and UK.
- [ ] Auto mode: the run adds a new physical interface that appears later (from the link-new events of 0421, or a 10 s rescan of `/sys/class/net`), with no restart and no config edit; a `link_change` event records it.
- [ ] A path that never had a link in a period is "not connected": it is not a Wi-Fi fault and does not lower availability (check against 0261 item 3).
- [ ] linkwatch stores, logs and prints no Wi-Fi password and asks for none.
- [ ] Test that fails on master: with a fake `/sys/class/net`, an interface that appears 30 s after the start is probed without a restart; a Wi-Fi interface that is not joined gives the `wifi_not_connected` check item with the nmcli step.
- [ ] This task changes `crates/lw-run/src/lib.rs` beyond appending; no other task owns that file while it runs (design 4.1).
- [ ] Web UI chain (design 4.1): not parallel with another UI task; `npm ci --ignore-scripts && npm run check && npm run build`, commit `dist`.
- [ ] Owned files: crates/lw-run/src/lib.rs, crates/lw-run/src/hot_add.rs, crates/lw-sense/src/link.rs, crates/lw-check/src/preflight_wifi.rs, crates/lw-check/src/readiness.rs, docs/ADVISOR.md, docs/INSTALL.md, crates/lw-web/src/**, src/web/ui/**, tasks/0434-*.md, crates/lw-sense/src/lib.rs, crates/lw-model/src/model.rs, crates/lw-model/src/model/event.rs, crates/lw-model/src/model/observer_samples.rs, crates/lw-config/src/config.rs, testdata/compat/session-fields.txt, CHANGELOG.md, src/web/ui/src/api/**

## How to check

Full CI on the CI host; UI check and build.
