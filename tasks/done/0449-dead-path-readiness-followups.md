---
id: 0449
title: Readiness follow-ups: no live path blocks, one level for a silent gateway, Ethernet codes, no-route code
status: done
priority: p1
size: s
depends: 0447
branch: t3/w44-0449
---

## Why

Review 0447 (Opus, .git/handover/review-0447-opus.md) and the 0447 worker report.
- f1: a host whose only path is dead (or all paths dead) gets GO WITH CAVEATS; CLI says "the run works", the card "The measurement works". Nothing is measured.
- f2: a silent gateway is the caveat `gateway_silent` in `check`, but `check --deep` adds blocking `path_isolation` for the same fault: two levels for one fault.
- f3: the repeat filter now compares the fix text: `wifi_power_save` and `random_mac` give one item per interface. Not in CHANGELOG, no test.
- Worker 1: `crates/lw-check/src/preflight_local.rs:81` maps every non-ok Ethernet line to `no_wired_path`, so Ethernet never shows the 0447 codes.
- Worker 2: the WARN line "no default route on this interface" has no code; a host with only that fault says GO.
Model: Sonnet. Kind: behaviour change (check readiness).

## Done when

- [x] A blocking code `no_live_path` when no configured interface has an IPv4 address and a gateway that answers (coordinator recommendation; owner may change). Test: one dead path gives NO-GO.
- [x] One level for a silent gateway in `check` and `check --deep` (state which and why).
- [x] Ethernet lines keep their 0447 code; `no_wired_path` only when no Ethernet line is ok.
- [x] A code for "no default route on this interface".
- [x] f3 in CHANGELOG with a test.
- [x] docs/ADVISOR.md, examples/linkwatch.toml, CHANGELOG. No new Verdict, cause or Attribution; golden diff none.

## How to check

- Full CI on the CI host. The tests are in `crates/lw-check/src/dead_path_tests.rs` and the table of
  `crates/lw-check/src/preflight_net.rs`.
