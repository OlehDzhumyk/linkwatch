---
id: 0221
title: Ethernet diagnostics: PHY telemetry and cable test
status: blocked
priority: p2
size: m
depends: 0762
branch:
---

## Why

Blocked, 2026-12-25: it waits for a cable for the test on a real host (owner; HANDOFF section 4).

Spec (accepted by the owner, 2026-12-23): [docs/design/ethernet-telemetry.md](../docs/design/ethernet-telemetry.md).
The text below is older. Where the two differ, the spec is right: task 0422 stores the sysfs counters already.
**Collection first: step E3 of the spec (link modes, EEE; raw values only) is task 0762 since 2026-12-23. It does not wait for E7.** Owner 2026-12-22: collect all possible data first, the analysis comes later. So 0762 does not wait for a reader.
Order of the rest ([docs/design/feature-interaction.md](../docs/design/feature-interaction.md), S6 and section 8): the check with a real bad cable (E7) first. Then
the link speed (E3, E4). E2, E5 and E6 wait for the result of E7. E8 and `n_eee_active` are "not now". E1 is done (task 0633).

Plan: [docs/DIAGNOSTICS-METHODS.md](../docs/DIAGNOSTICS-METHODS.md), layer "Ethernet".
Ids: FS = FAILURE-SCENARIOS, IA = INCIDENT-ATTRIBUTION §7 and §10, H = HOST-ISOLATION-SCENARIOS.
Today `check` reads speed, duplex and CRC counters once, since boot (`crates/lw-check/src/host.rs`).
The monitor records only carrier loss (IA A31). A cable with CRC bursts and no carrier drop gives
an Ethernet incident with no cause, and the reference path looks healthy to Observer Trust (H9, H20).

1. **Feasibility.** Possible, no router access. Limits: many home NICs (`r8169`, USB `r8152`) fill
   only part of the ethtool statistics; EEE GET works only when the driver and PHY support it;
   `ext_state` (why a link is down) is rare. Counters are since boot: we use deltas.
2. **How.**
   - sysfs, every host sample, per wired interface: `/sys/class/net/<if>/statistics/`
     `rx_crc_errors`, `rx_frame_errors`, `rx_length_errors`, `rx_missed_errors`, `rx_fifo_errors`;
     `/sys/class/net/<if>/carrier_down_count`, `speed`, `duplex`.
   - ethtool generic netlink (family `ethtool`, kernel ≥ 5.6; names from
     `include/uapi/linux/ethtool_netlink.h`), at start and every 60 s:
     `ETHTOOL_MSG_LINKMODES_GET` (`ETHTOOL_A_LINKMODES_SPEED`, `_DUPLEX`, `_AUTONEG`, `_OURS`,
     `_PEER`: downshift = both sides advertise 1000 but the link runs at 100);
     `ETHTOOL_MSG_EEE_GET` (`ETHTOOL_A_EEE_ENABLED`, `_ACTIVE`, `_TX_LPI_ENABLED`);
     `ETHTOOL_MSG_LINKSTATE_GET` (`ETHTOOL_A_LINKSTATE_EXT_STATE`, `_EXT_SUBSTATE`, `_EXT_DOWN_CNT`
     when present); `ETHTOOL_MSG_STATS_GET` group `ETH_MAC` (`FrameCheckSequenceErrors`) when present.
   - Code and model: the socket and the raw values are those of task 0762; `common_max_mbps` and `eee_active` are fields of
     `LinkCounters` (`crates/lw-model/src/model/run_counters.rs`, spec section 3.1). There is no field `downshift`.
   - Core rule (`attribution/network.rs`): new network cause `nic_errors` on a wired episode when CRC
     or frame errors grow in `[start − 30 s, end + 15 s]`, or speed or duplex changed in that window.
     It does not contradict a host suspect: the network card is a part of this computer (spec 4.2).
     A transmit watchdog of the card in the same second wins (task 0659). Another failed path or a router event: no cause.
     Observer Trust: only `caution` (spec 4.3), never `polluted`. Session finding `f_nic_downshift`. EEE: a note `n_eee_active` on carrier-loss
     incidents of a path with EEE active (H20); linkwatch never changes the setting.
   - `check` uses the same reader (no second copy of the rule).
   - Capability: none. ethtool GET requests are unprivileged; on `EPERM` or `EOPNOTSUPP` skip the
     field with a debug log. Cost: about 8 sysfs reads per wired interface per host sample and one
     netlink round trip per 60 s.
3. **Scenarios.**
   1. Bad patch cable (H9, IA A31 variant). Setup: a crushed cable; link stays at 1000 Mbit/s; CRC
      bursts; a 3 s Ethernet loss at 21:00; Wi-Fi fine. Monitor: `crc_delta` 1200 at 21:00:10, no
      carrier drop. Rule: cause `nic_errors`. Result: `network`, high, verdict `wired_problem`,
      cause "cable, port or network card". Today: `network`, medium, no cause. Surfaces: headline,
      incident cause (web, Markdown, support pack EN and UK, kept out of the ISP ticket), advice
      "replace the patch cable or use another router port", alert.
   2. Downshift. Monitor: 100 Mbit/s full duplex; both sides advertise 1000. No outage. Result: one
      finding `f_nic_downshift`, Observer Trust `caution`, `check` item. No incident.
   3. Negative: router reboot. Both paths `lan_down`; Ethernet carrier drops; no CRC; router uptime
      goes back. Result: `router_problem`, cause `router_reboot`. `nic_errors` stays unset; the
      cable is not blamed.
   4. Negative: CRC errors on the reference Ethernet during a 20 s Wi-Fi-only drop. Result: the
      Wi-Fi incident keeps its attribution and cause; the Ethernet path still counts as comparable
      (it answered). Only Observer Trust shows the CRC errors.
   5. EEE flaps (H20). Monitor: `eee_active` true; carrier down and up 4 times per night, 2 s each,
      no CRC. Result: `network`, cause `carrier_loss`, note `n_eee_active`, advice "turn EEE off on
      this card" (with the `ethtool --set-eee` command as text for the user).
4. **Test plan.** TLV parser tests for LINKMODES, EEE and LINKSTATE replies (synthetic bytes);
   sysfs delta tests in a temp tree (counter reset, missing files); attribution rows for scenarios
   1, 3, 4; Observer Trust rows. Fails on master: scenario 1 has no `nic_errors` cause and medium
   confidence.
5. **Core** (verdict accuracy for wired incidents; observer blind spots H9, H20). Order: third.

Correction, 2026-12-26 (backlog check; it wins over the text of this file): "The monitor records only carrier loss" is false. The counters record keeps the cable counters since 0422. The socket and the raw values belong to 0762. No `nic_errors` cause exists yet.

## Done when

- [ ] First: the check with a real bad cable (E7) says which cards count errors. No growth on common cards: the CRC rule stops, and only the link speed stays.
- [ ] The socket and the raw values of 0762 are used, not copied.
- [ ] The field names are those of the specification (`common_max_mbps`, `eee_active` on the link counters), not `HostSample.nic`. Old sessions load unchanged; golden files do not change.
- [ ] Cause `nic_errors`, trust reasons and `f_nic_downshift` with named limits; rows for scenarios 1, 3, 4 pass; scenario 1 fails on master.
- [ ] `check` reads through the same code; its existing tests pass.
- [ ] Every surface: headline cause, Markdown, support pack EN and natural UK, advice, alert, locales, ts-rs bindings, `dist`; INCIDENT-ATTRIBUTION §5a and §9 rows 14 and 19 updated; HOST-ISOLATION H9, H20 updated; CHANGELOG.

- [ ] The cable test in `check --deep --cable` (from the dropped task 0229).

- [ ] (Audit 2026-12-23, H9 and H40.) The analyzer reads the `counters` record. When the driver gives no error counters, the report of a cable-only session says that the cable was not judged.

## How to check

The checks of AGENTS.md "Verifying".
Files you own: `crates/lw-sense/src/{lib,host}.rs`, `crates/lw-sense/src/run_counters/**`, `crates/lw-check/src/host.rs`, `crates/lw-model/src/model.rs`, `crates/lw-model/src/model/run_counters.rs`, `crates/lw-core/src/analyze/attribution/**`, `crates/lw-core/src/analyze/attribution_tests.rs`, `crates/lw-core/src/analyze/stages/observer.rs`, `crates/lw-core/src/analyze/detect.rs`, `crates/lw-core/src/verdict/**`, `crates/lw-router/src/advice.rs`, `crates/lw-support-report/src/**`, `src/web/ui/src/{locale_en,locale_uk}.ts`, `src/web/ui/src/api/**`, `src/web/ui/dist/**`, `docs/{HOST-ISOLATION-SCENARIOS,INCIDENT-ATTRIBUTION}.md`, `CHANGELOG.md`, `tasks/0221-*.md`.
