---
id: 0220
title: N2: nl80211 listener for every scan (H6) and driver reset with the same ifindex (H2)
status: done
priority: p2
size: m
depends: 
branch: t3/task-0220-on-base
---

## Why

Plan: [docs/DIAGNOSTICS-METHODS.md](../docs/DIAGNOSTICS-METHODS.md), layer "observer host".
Ids: FS = FAILURE-SCENARIOS, IA = INCIDENT-ATTRIBUTION §7 and §10, H = HOST-ISOLATION-SCENARIOS.
Today `Sample.scan_active` is true only for our own scan thread (FS B9). A scan by NetworkManager or
`wpa_supplicant` is not seen (H6). A driver reset is seen only when the `ifindex` changes (FS B1);
a firmware restart that keeps the netdev is not seen (H2).

1. **Feasibility.** Possible, no router access. Limits: a scan event does not name the process
   that asked; we compare it with the time of our own trigger. Firmware-offloaded background scans
   and some scheduled scans send no event. A firmware crash dump appears only when the driver
   supports `devcoredump` and the kernel has `CONFIG_DEV_COREDUMP` (Debian and Ubuntu kernels do);
   otherwise only weaker signals remain. `/dev/kmsg` is not used: the service has
   `ProtectKernelLogs=yes` and no `CAP_SYSLOG`.
2. **How.**
   - Scan: a second generic netlink socket joins the nl80211 multicast group `scan`
     (`GenlSocket::open_multicast`, as `MlmeListener` does for `mlme`). Events:
     `NL80211_CMD_TRIGGER_SCAN` (start; `NL80211_ATTR_IFINDEX`, `NL80211_ATTR_SCAN_FREQUENCIES`),
     `NL80211_CMD_NEW_SCAN_RESULTS` and `NL80211_CMD_SCAN_ABORTED` (end). Keep "scan open since"
     per ifindex with a cap `EXTERNAL_SCAN_MAX_S` = 15 s, so a lost end event does not flag forever.
     A start within 2 s of our own trigger is ours; any other is external.
   - Code: new `crates/lw-sense/src/wifi/scan_listen.rs` (parser and state machine); one listener
     thread in `crates/lw-run/src/wifi_tasks.rs`; the tick sets `scan_active` for any scan and a new
     `Sample.scan_external` when it was not ours. `crates/lw-sense/src/wifi/mod.rs` is in the size
     baseline (924 lines): add only the module line.
   - The existing suspect `scan` (scope: this Wi-Fi interface) covers external scans. The evidence
     text says "a scan by another program"; advice names the fix (turn off `bgscan`, or lock the
     BSSID in the network manager).
   - Soft reset, signals by strength: (a) a new entry in `/sys/class/devcoredump/` whose
     `failing_device` link resolves to `/sys/class/net/<if>/device`; (b) `carrier_changes` grows,
     the station connected time (`NL80211_STA_INFO_CONNECTED_TIME`) goes back near 0, the BSSID is
     the same, and there is no `WifiDisconnect` by the AP, no timeout and no `Roam` within ±15 s;
     (c) `/sys/class/net/<if>/statistics/rx_packets` goes backwards. (a) emits the existing
     `HostAlert driver_reset` (detail `devcoredump`), so the strong suspect `DriverReset` and its
     +5 s timing rule apply. (b) and (c) emit `driver_reset_soft`: a new weak suspect
     `DriverResetSoft`, scope this interface. New file `crates/lw-sense/src/reset_watch.rs`.
   - Capability: none new. Joining the `scan` group and listing `/sys/class/devcoredump` are
     unprivileged. Cost: event driven; one directory listing and one sysfs read per host sample.
3. **Scenarios.**
   1. NetworkManager background scan (H6). Setup: `scan_s = 0` in linkwatch; NetworkManager scans
      every 120 s at −70 dBm. Monitor: `TRIGGER_SCAN` at t, `NEW_SCAN_RESULTS` at t+2.6 s, 2 Wi-Fi
      ticks lost, Ethernet fine. Rule: `scan` explains 2 ticks + 2 s. Result: `observer_confirmed`,
      high. Today: `network`, medium. Surfaces: evidence "scan by another program", Observer Trust
      `caution`, advice, Markdown, support pack (kept out of the ISP ticket), web.
   2. Negative: external scan, and the AP sends deauth reason 4 at t+1 s. Result: as IA A17,
      `host_and_network`, high. It must not be `observer_confirmed`.
   3. Negative: external Wi-Fi scan during an Ethernet outage. Rule: scope. Result: `network` (IA A3).
   4. Firmware crash with the same ifindex (H2). Setup: the Wi-Fi firmware asserts and restarts.
      Monitor: `/sys/class/devcoredump/devcd1` for the Wi-Fi device at t−1 s; Wi-Fi down 6 s;
      Ethernet fine. Rule: `DriverReset` at −1 s (≤ +5 s), scope this interface. Result:
      `observer_confirmed`, high. Today: `network`, medium. Advice: update the firmware or driver.
   5. Soft reset without a dump. Monitor: `carrier_changes` +2, connected time back to 3 s, same
      BSSID, no AP disconnect, no roam. Result: `observer_likely`, low.
   6. Negative: a mesh node loses power. Monitor: the association times out (`timed_out`) and
      carrier drops. Rule: `ap_disconnect` contradicts `DriverResetSoft`. Result: `network`.
4. **Test plan.** Parser tests for scan multicast messages (TLV bytes built in the test); state
   machine test with a lost end event (cap 15 s); host test with a temp sysfs tree where a
   devcoredump entry appears; attribution rows for scenarios 1, 2, 4, 5, 6. Fails on master:
   scenarios 1 and 4 give `network`.
5. **Core** (observer blind spots H6, H2). Order: second, after 0219.

## Done when

- [x] An external scan sets `scan_active` and `scan_external`; our own scan sets only `scan_active`; a lost end event clears after 15 s.
- Collector half done (`crates/lw-sense/src/reset_watch.rs:80-106` emits both alerts); the weak suspect moved to 0600: Devcoredump for the Wi-Fi device emits `driver_reset`; the soft signals emit `driver_reset_soft` with a weak suspect and a named limit.
- Moved to 0600: Attribution rows for scenarios 1, 2, 4, 5, 6 pass; scenarios 1 and 4 fail on master. Golden files do not change.
- Moved to 0600: Every surface: evidence `Msg`, advice, Observer Trust reason, Markdown, support pack EN and natural UK, locales, ts-rs bindings, `dist`; HOST-ISOLATION H2 and H6 marked done; CHANGELOG.

## How to check

`TARGET_VOLUME=lw-target-0220 scripts/ci.sh --docker`.
Files you own: `crates/lw-sense/src/wifi/{scan_listen,mod}.rs`, `crates/lw-sense/src/{reset_watch,host,lib}.rs`, `crates/lw-run/src/{wifi_tasks,tick}.rs`, `crates/lw-model/src/model.rs`, `crates/lw-core/src/analyze/attribution/**`, `crates/lw-core/src/analyze/attribution_tests.rs`, `crates/lw-core/src/analyze/stages/observer.rs`, `crates/lw-router/src/advice.rs`, `crates/lw-support-report/src/**`, `src/web/ui/src/{locale_en,locale_uk}.ts`, `src/web/ui/src/api/**`, `src/web/ui/dist/**`, `docs/HOST-ISOLATION-SCENARIOS.md`, `CHANGELOG.md`, `tasks/0220-*.md`.

## Follow-ups

- Part a, item 2: done (brief 0220-i2): listener task `scan_events`, tick wiring, `Sample.scan_external`.
- Moved to 0600: Part a, H6 surfaces: the evidence text "a scan by another program" (`Msg`, from
  `scan_external`), its advice (turn off `bgscan`, lock the BSSID) and the Observer Trust reason.
  Today the existing `scan` suspect explains such an outage with the text of our own scan.
- Moved to 0600: Attribution rows for scenarios 1-3 (external scan) at the analysis layer, with the surfaces above.
- Covered by task 0593: Item 2 (review i2 r1 f2): `own_trigger` stays set when `trigger_scan` fails (ENETDOWN), so an
  external start within 2 s is marked ours. Only the label is wrong (`scan_active` is true anyway).
  Clear the mark on a trigger error.
- Moved to 0600: Item 2 (review i2 r1 f3): `docs/HOST-ISOLATION-SCENARIOS.md` signal table row of H6 still says
  future; H6 text says done.
- Part b: weak suspect `DriverResetSoft` (also: an AP disconnect in the 15 s after a soft sign
  contradicts it; a soft sign next to a `driver_reset` is the same reset), advice, surfaces.
- Moved to 0598: Part b (r1 f2): the `rx_packets` going backwards rule fires on a 32-bit counter wrap (near 2^32, about 50 days at 1000 pps) and on a netdev re-creation (a second alert next to the `driver_reset` of `IfindexWatch`). Part b must ignore a back step near 2^32 (require a small new value, for example `b < a/2`) and skip it after an ifindex `driver_reset`. Also guard the carrier rule: no `WifiDisconnect` of any kind and no `LinkChange` down between the two polls.
