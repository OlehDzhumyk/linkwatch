---
id: 0310
title: "1.0 A1: a committed one-path golden fixture that names a layer with gateway evidence"
status: done
priority: p1
size: s
depends: 0300
branch: t3/w11-compat-on-base
---

## Why

docs/RELEASE-1.0.md A1. Task 0300 lets one Wi-Fi path name the line, the internet or DNS when
its episode proves the router answered (ADR 0010). The unit tests show it; no golden fixture
of a whole one-path session does.

## Done when

- [x] `testdata/golden/one-path-wifi/` (synthetic, `store::synth`): one clean `wan_down` episode
      (named layer, headline with "the router itself is not excluded"), one mixed episode
      (`single_path`), one episode at -78 dBm with proof (not blinded).
- [x] `expect.json` and `snapshot.json` pinned; the Golden-change trailer names the new fixture.

## How to check

`TARGET_VOLUME=lw-target-0310 sh scripts/verify-changed.sh`.

## Result

- Made by `scripts/make-synthetic-fixtures.py` (not `store::synth`, as the other synthetic
  fixtures). One path `wlo1` with a `wifi` stream for the signal.
- Episodes: `wan_down` 40 s -> `internet_problem`; `wan_down` 20 s with 4 `lan_down` ticks (80 %
  router answers) -> `single_path`; `isp_down` 30 s at -78 dBm -> `line_problem`, `blinded: []`,
  with the evidence line `a_weak_signal`. Headline `single_internet`.
- The expectations were written by `LINKWATCH_UPDATE_GOLDEN=1 cargo test` on macOS, in a scratch
  copy with `lw-sense` cut to its `clock` module (netlink). That update changed no existing golden
  file. The CI host checks them on Linux with the whole tree.
- The check command of this task (local Docker) was not used: the brief says CI host only.
