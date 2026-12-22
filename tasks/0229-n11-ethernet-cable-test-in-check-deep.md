---
id: 0229
title: N11: Ethernet cable test (pair status and fault distance) in `check --deep --cable`
status: dropped
priority: p3
size: s
depends: 0221, 0133
branch:
---

## Why

Plan: [docs/DIAGNOSTICS-METHODS.md](../docs/DIAGNOSTICS-METHODS.md), layer "Ethernet".
Ids: FS = FAILURE-SCENARIOS, IA = INCIDENT-ATTRIBUTION §7 and §10, H = HOST-ISOLATION-SCENARIOS.
0221 shows that a cable is bad (CRC errors, downshift). A cable test says which pair is open or
shorted and at what distance, so the user knows whether to replace the patch cable or call an
electrician for the wall cable (H9).

1. **Feasibility.** Possible only on a PHY and driver that implement cable test (many Marvell,
   Microchip and Broadcom PHYs; most `r8169` and USB adapters do not). Limits: the test drops the
   link for seconds, so it runs only on request from `check --deep --cable <if>`, never in the
   monitor; it needs `CAP_NET_ADMIN` (the CLI runs as root or with the capability); not for Wi-Fi.
   Distance accuracy depends on the PHY (about ±1 m).
2. **How.**
   - ethtool generic netlink (0221's socket): `ETHTOOL_MSG_CABLE_TEST_ACT` with
     `ETHTOOL_A_CABLE_TEST_HEADER`; results arrive on the multicast group `monitor` as
     `ETHTOOL_MSG_CABLE_TEST_NTF`: `ETHTOOL_A_CABLE_TEST_NTF_STATUS` (started, completed), nested
     `ETHTOOL_A_CABLE_NEST_RESULT` (`_PAIR`, `_CODE`: OK, OPEN, SAME_SHORT, CROSS_SHORT, UNSPEC) and
     `ETHTOOL_A_CABLE_NEST_FAULT_LENGTH` (`_PAIR`, `_CM`). Raw TDR (`ETHTOOL_MSG_CABLE_TEST_TDR_ACT`)
     is not used: raw amplitudes are hard to explain. Timeout 10 s.
   - Code: `crates/lw-sense/src/ethtool/cable.rs`; `check` item `cable <if>` in
     `crates/lw-check/src/deep.rs`. Refuse while a monitor session runs on that interface (the
     data-dir lock is held), with a clear text; no `--force` (the drop would become an incident).
   - Capability: `CAP_NET_ADMIN` (already in the service, but the CLI needs it too). Cost: one
     request; the link is down for the test time.
3. **Scenarios.**
   1. Broken pair. Setup: a wall cable with pair C cut. 0221 showed a downshift to 100 Mbit/s.
      Command: `check --deep --cable eth0`. Result: item Fail "pair C open at 7 m"; advice "the
      fault is in the wall cable or the socket, not the patch cable" when the distance is longer
      than the patch cable the user names; CLI text in EN (check output has no UK today).
   2. Negative: unsupported PHY (`EOPNOTSUPP`). Result: item Info "this network card cannot test
      cables", not Fail.
   3. Negative: the monitor runs. Result: refused with "stop the monitor first"; no link drop.
   4. Negative: a Wi-Fi interface. Result: skipped.
4. **Test plan.** Parser test for `CABLE_TEST_NTF` (synthetic bytes, pairs A-D, OPEN at 700 cm);
   check item table for scenarios 1-4; one `#[ignore]` real test. Fails on master: no cable item.
5. **Peripheral** (a preflight tool; it does not change the verdict). Frozen until after release
   0.14.0 (task 0133). Order: after 0221.

## Done when

- [ ] `check --deep --cable <if>` prints pair results and fault distance, or Info when unsupported.
- [ ] It refuses while the monitor holds the lock; a test covers it.
- [ ] Parser and item tables pass; docs/FEATURES.md and HOST-ISOLATION §3.1 mention the option; CHANGELOG.

## How to check

`TARGET_VOLUME=lw-target-0229 scripts/ci.sh --docker`.
Files you own: `crates/lw-sense/src/ethtool/cable.rs`, `crates/lw-sense/src/ethtool/mod.rs`, `crates/lw-check/src/{deep,lib}.rs`, `src/main.rs`, `src/cli/**`, `docs/{FEATURES,HOST-ISOLATION-SCENARIOS}.md`, `CHANGELOG.md`, `tasks/0229-*.md`.

## Dropped

Spec (2026-12-22, draft for the owner): [docs/design/ethernet-telemetry.md](../docs/design/ethernet-telemetry.md), section 5.

Merged into 0221 (owner yes, 2026-12-21).
