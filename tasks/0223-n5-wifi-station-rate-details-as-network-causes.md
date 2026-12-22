---
id: 0223
title: N5: Wi-Fi station details (MCS, NSS, width, expected throughput, beacon loss, failed tx, reason classes, antenna chains) as network causes
status: done
priority: p2
size: m
depends: 
branch:
---

## Why

Plan: [docs/DIAGNOSTICS-METHODS.md](../docs/DIAGNOSTICS-METHODS.md), layer "Wi-Fi radio".
Ids: FS = FAILURE-SCENARIOS, IA = INCIDENT-ATTRIBUTION §7 and §10, H = HOST-ISOLATION-SCENARIOS.
Today the station poll keeps signal, bitrate, retries, `tx_failed` and `beacon_loss`
(`crates/lw-sense/src/wifi/`), but the analyzer only sums `tx_failed` and `beacon_loss` per session
(`IfaceReport.beacon_loss_total`). A Wi-Fi drop at good signal and a channel below 70 % busy gets no
cause. Disconnect reason codes are shown as names, not used.

1. **Feasibility.** Possible, no router access. Limits: the fields depend on the driver. `iwlwifi`,
   `mt76` and `ath11k` fill most; `brcmfmac` (Raspberry Pi) fills few (no MCS, no expected
   throughput). Access points use reason codes loosely; a class is a hint, not proof.
2. **How.**
   - The same request (`NL80211_CMD_GET_STATION`, every `wifi_s`). Parse more of
     `NL80211_ATTR_STA_INFO`: `NL80211_STA_INFO_INACTIVE_TIME`, `_EXPECTED_THROUGHPUT` (kbit/s),
     `_RX_DROP_MISC`, `_BEACON_RX`, `_BEACON_SIGNAL_AVG`, `_ACK_SIGNAL_AVG`, `_CHAIN_SIGNAL` (per
     antenna), `_FCS_ERROR_COUNT`; inside `_TX_BITRATE` and `_RX_BITRATE` (`enum nl80211_rate_info`):
     `NL80211_RATE_INFO_MCS`, `_VHT_MCS`, `_VHT_NSS`, `_HE_MCS`, `_HE_NSS`, `_HE_GI`, `_SHORT_GI`,
     and the width flags `_40_MHZ_WIDTH`, `_80_MHZ_WIDTH`, `_160_MHZ_WIDTH`, `_320_MHZ_WIDTH`.
   - Code: new `crates/lw-sense/src/wifi/rate_info.rs` (nested parser). Model: optional
     `WifiStation.tx_mcs`, `tx_nss`, `tx_rate_width_mhz`, `expected_tput_mbps`, `beacon_rx`,
     `rx_drop_misc`, `chain_signal_dbm` (at most 4 values).
   - Core rules (`attribution/network.rs`), not independent (like `weak_signal`):
     `rate_collapse` = median tx MCS in `[start − 60 s, end]` at least `RATE_DROP_STEPS` (4) below
     the session median at the same NSS, or expected throughput below 10 % of the session median;
     `beacon_loss` = beacon-loss delta ≥ `BEACON_LOSS_MIN` in `[start − 10 s, end]`;
     `tx_failures` = failed-tx rate above `TX_FAILED_RATE`. Reason classes for `WifiDisconnect`
     (text and advice only; `ap_disconnect` stays the independent cause): `inactivity` (4),
     `ap_busy` (5), `steering` (12 with a following roam), `auth` (2, 15, 23), `local` (3).
   - Observer: chain signals that differ by at least `CHAIN_IMBALANCE_DB` (10 dB) in most samples
     mean a loose or broken antenna on the monitor: Observer Trust `caution` reason
     `t_antenna_imbalance` and a note on `weak_signal` causes.
   - Capability: none. Cost: the same netlink reply; about 20 more attributes parsed per poll.
3. **Scenarios.**
   1. Interference at good signal. Setup: 2.4 GHz; a microwave oven runs; signal stays −55 dBm;
      channel 50 % busy. Monitor: MCS 7 → 0, failed tx rises, a 5 s Wi-Fi drop, Ethernet fine.
      Rule: causes `rate_collapse`, `tx_failures`. Result: `network`, medium, cause "radio
      interference: the rate collapsed at good signal". Today: `network`, medium, no cause.
      Surfaces: incident cause (web, Markdown, support pack EN and UK), advice "use 5 GHz or another
      channel".
   2. The AP stops sending beacons. Monitor: beacon loss +30, then an association timeout. Result:
      `network`, high (`ap_disconnect`), with `beacon_loss`; text "the access point went silent".
   3. AP overloaded. Monitor: deauth by the AP, reason 5, three times in an evening. Result:
      `network`, high; class `ap_busy`; advice "the access point has too many clients".
   4. Negative: Raspberry Pi with `brcmfmac`. No MCS fields. Result: the same as today; no
      "unknown rate" text anywhere; golden files do not change.
   5. Negative (observer): the monitor's two antennas read −48 and −66 dBm all night. Result:
      Observer Trust `caution`, `t_antenna_imbalance`; Wi-Fi incidents keep their attribution; the
      advice says "check the antenna cable of the monitor", not "move the router".
4. **Test plan.** Parser tests for nested rate info (HT, VHT, HE samples as synthetic bytes);
   network-cause rows in `attribution_tests.rs` for scenarios 1-3; Observer Trust row for scenario
   5; reason-class table. Fails on master: scenario 1 has no cause.
5. **Core** (names Wi-Fi causes that today have none; one observer hardware check). Order: fifth.

## Done when

- [x] The new station fields parse from synthetic HT, VHT and HE replies; missing fields stay `None`.
- Moved to 0600: Causes `rate_collapse`, `beacon_loss`, `tx_failures` with named limits and reasons; rows for scenarios 1-3 pass; scenario 1 fails on master.
- Moved to 0600: Reason classes and the antenna-imbalance trust reason are tested; golden files do not change.
- Moved to 0600: Every surface: cause and class `Msg` codes, advice, Markdown, support pack EN and natural UK, locales, ts-rs bindings, `dist`; INCIDENT-ATTRIBUTION §5a updated; CHANGELOG.

## How to check

`TARGET_VOLUME=lw-target-0223 scripts/ci.sh --docker`.
Files you own: `crates/lw-sense/src/wifi/{rate_info,mod}.rs`, `crates/lw-model/src/model.rs`, `crates/lw-core/src/analyze/{accs,ingest}.rs`, `crates/lw-core/src/analyze/attribution/**`, `crates/lw-core/src/analyze/attribution_tests.rs`, `crates/lw-core/src/analyze/stages/{facts,observer}.rs`, `crates/lw-router/src/advice.rs`, `crates/lw-support-report/src/**`, `src/web/ui/src/{locale_en,locale_uk}.ts`, `src/web/ui/src/api/**`, `src/web/ui/dist/**`, `docs/INCIDENT-ATTRIBUTION.md`, `CHANGELOG.md`, `tasks/0223-*.md`.

## Follow-ups

- Part a done (collector: station fields, compat lists, binding); bundle fields (`crates/lw-store/src/evidence/redact.rs`, 0516a2) and causes = part b.
