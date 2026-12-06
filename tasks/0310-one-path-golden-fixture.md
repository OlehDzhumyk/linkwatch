---
id: 0310
title: "1.0 A1: a committed one-path golden fixture that names a layer with gateway evidence"
status: todo
priority: p1
size: s
depends: 0300
branch:
---

## Why

docs/RELEASE-1.0.md A1. Task 0300 lets one Wi-Fi path name the line, the internet or DNS when
its episode proves the router answered (ADR 0010). The unit tests show it; no golden fixture
of a whole one-path session does.

## Done when

- [ ] `testdata/golden/one-path-wifi/` (synthetic, `store::synth`): one clean `wan_down` episode
      (named layer, headline with "the router itself is not excluded"), one mixed episode
      (`single_path`), one episode at -78 dBm with proof (not blinded).
- [ ] `expect.json` and `snapshot.json` pinned; the Golden-change trailer names the new fixture.

## How to check

`TARGET_VOLUME=lw-target-0310 sh scripts/verify-changed.sh`.
