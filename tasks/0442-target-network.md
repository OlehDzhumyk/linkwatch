---
id: 0442
title: target network: record the network at start, a different network starts a new session, check names the measured network
status: doing
priority: p1
size: s
depends:
branch: t3/w30-0442
---

## Why

A session continues within 12 h when point, label, note and measurement keys match (crates/lw-run/src/session_choice.rs). The network is not compared. A device moved to another place, or Wi-Fi that joins another known network, mixes two networks in one report and can blame the wrong ISP (owner 2026-12-08: before 1.0).

## Done when

- [ ] Step 1: a short spec (Opus) with the owner's yes: what "the same network" means (gateway MAC, subnet, SSID or BSSID set; DHCP renewal and roaming are the same network), new session or a marked split, behaviour per path.
- [ ] A restart on a different network opens a new session.
- [ ] A change during a run is recorded and the report names it; the verdict does not mix the two networks.
- [ ] `check` names the network that is measured (no SSID in support packs at Strict).
- [ ] INSTALL: keep auto-connect on for the target Wi-Fi only.
- [ ] Owned files: docs/design/**

## How to check

Set by the spec.
