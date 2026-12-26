# Host Isolation, Calibration & Self-Check Scenarios (`H1`–`H43`)

> Status: design reference. `check --deep`, single-node `calibrate`, part of the sentinels and the Observer Trust Score are built; items marked **future** are not (see "Status" at the end)
> Audience: future engineering agents, maintainers, operators

This document extends the failure scenarios (`B1`–`B12` in [FAILURE-SCENARIOS.md](FAILURE-SCENARIOS.md)) to cover subtle host, adapter, OS, cable, and timing artefacts that cause an observer box or laptop to look like a Wi-Fi, router, or ISP failure — or that skew `compare`, `advice`, and `support_report`.

---

### Status words

Each row was compared with the code at `365a80d5` (2026-12-23). `State` uses these words. One row can have two, for two parts:

| Word | Meaning |
|---|---|
| **proved** | A test fails if the behaviour goes away. |
| **code only** | The code does it. No test holds it. |
| **wrong** | The program does something else than the right answer. |
| **not built** | Nothing does it. |

A **wrong** row names its trial: a synthetic session of 1 s ticks that ran through `Analyzer` on that day. The trials are
not in the repository. Rows H25 to H43 come in pairs: a host fault that looks like the network, and a real network fault
beside a host sign.

---

## 1. Goal & Core Principle

Every diagnostic verdict must prove two things before blaming the network:
1. **The fault is not inside the measuring host, its USB/PCIe NIC, OS scheduler, background traffic, VPN, or patch cable.**
2. **When comparing two rooms/devices, hardware bias (`ΔRSSI`, `ΔRTT`, clock drift) is bounded or calibrated.**

Instead of relying solely on coarse 10-second CPU averages or static boot-time checks, the monitor combines:
- Deep preflight verification (`linkwatch check --deep`)
- Optional baseline & paired co-located calibration (`linkwatch calibrate`)
- Zero-overhead per-second passive sentinels
- A per-session **Observer Trust Score** (`Clean | Caution | Polluted`) built by `analyze` and read by `support_report` and by `compare` (rule M15: a polluted point confirms nothing and denies nothing; `crates/lw-core/src/compare/trust.rs`). The router advice (`lw-router`) does not read it: **future**.

---

## 2. Realistic Host & Observer Scenarios (`H1`–`H43`)

### H1. Micro-Stalls from Scheduler / IO Contention Hidden in 10 s Averages
- **What happens:** A 1.5-second freeze in host scheduling (log rotation, background `apt`, swap stall) misses a single 1 s probe deadline, yet 10 s `cpu_pct` stays under `20%`.
- **Signals:**
  - Late start or long run of a tick on the monotonic clock.
  - Linux PSI (`/proc/pressure/cpu`, `/proc/pressure/io` `some avg10`).
  - Optional loopback `127.0.0.1` ICMP/UDP echo sanity check during `--deep` self-test.
- **Mapping:** A late tick -> mark sample `overrun = true` -> `IncidentOrigin::Observer`.
- **State:** **proved** for `overrun` (`crates/lw-run/src/tick/timing.rs`: a late start, a run longer than 1.5 periods, or an RTT above the probe timeout; tests `a_host_stall_marks_the_stalled_tick_and_not_the_next_tick_on_time`, `an_rtt_above_the_probe_timeout_marks_the_tick`). A freeze that is shorter than the limit sets no flag, by design. Two finer values are recorded and no rule reads them: `host_ms` (the part of an echo RTT that this host added, task 0641) and the PSI stall time in each 10 s `counters` record. There is no `tick_slip_ms` field.

### H2. Silent Wi-Fi Driver / Firmware Reset Keeping Same `ifindex`
- **What happens:** Modern Wi-Fi drivers (`iwlwifi`, `mt7921e`, `rtw89`) reset MAC/firmware without removing the netdev (`ifindex` stays identical, so the `ifindex`-change detector of the tick, `link::IfindexWatch`, misses it).
- **Signals:**
  - Sudden drop of `/sys/class/net/<if>/statistics/rx_packets` or nl80211 `inactive_ms` jump without an AP deauth frame (`by_ap = None`, `timed_out = false`).
  - `/sys/class/net/<if>/carrier_changes` increment without AP-initiated disconnect.
- **Mapping:** Emit `HostAlert { alert: "driver_reset_soft", detail }`; classify simultaneous wireless drop as `IncidentOrigin::Observer`.
- **State:** collect **proved** (task 0220 part a, `crates/lw-sense/src/reset_watch.rs`, tests `h2_*`): a devcoredump of the Wi-Fi device gives `driver_reset`; the weak signs give `driver_reset_soft`. The mapping is **wrong** today: the analyzer reads only `driver_reset`. Trial: Wi-Fi out for 6 s, cable good, `driver_reset_soft` 1 s after the start: `network`, `medium`, host 0 s. The weak suspect and its guards are task 0600 step 1. An access point restart gives the same sign, so the sign is never proof.

### H3. USB Wi-Fi / Ethernet Adapter Autosuspend or Bus Reset
- **What happens:** USB-C dock or USB Wi-Fi dongle enters USB `auto` suspend or suffers transient brownout on a shared port, dropping carrier for 3–8 s.
- **Signals:**
  - `/sys/class/net/<if>/device/../power/control == "auto"` (check at startup + `check --deep`).
  - `carrier_changes` delta + USB `power/runtime_status`.
- **Mapping:** Preflight `Warn` + fix (`usbcore.autosuspend` / udev rule); attribute USB carrier bounce to `Observer`.
  A removed adapter gives a `driver_reset` alert with `cause: gone` (task 0334); it blames the
  observer only when it comes at most 1.5 ticks after the outage began. A dongle pulled during a
  real outage that began earlier is a consequence: the outage stays a network incident.
- **State:** **proved** for one adapter without a carrier event (`crates/lw-core/src/analyze/attribution/candidates.rs`, tests `a11b_gone_alert_window_is_one_and_a_half_ticks`, `a_dongle_pulled_during_a_real_outage_does_not_take_the_blame`). **Wrong** for a USB *cable* adapter that also reports its carrier loss: the loss counts as network evidence against the reset. Trial: cable out for 6 s, `gone` and carrier loss in the first second: `host_and_network`, 1 network incident. Without the carrier event the same session gives `observer_confirmed`. Task 0659 corrects it. No rule reads `runtime_status`. Two adapters on one dock: H27.

### H4. Host's Own Background Traffic Saturating the Link
- **What happens:** OS updates, cloud backup, or large downloads run *on the monitor host itself* (outside `linkwatch`'s built-in speedtest), causing latency spikes or short drops that look like idle ISP bufferbloat or Wi-Fi failure.
- **Signals:**
  - Compare `rx_delta + tx_delta` (bytes/s on the probe interface) against sustained bulk thresholds (e.g., `> 10 Mbit/s` for `>= 3 s`), calculated by the analyzer for each tick (`Opts::self_traffic_bps`). The sample has no field for it.
- **Mapping:** The strong suspect `SelfTraffic` explains a short outage of that path; stalls in this time do not count; the ticks are not in the idle RTT baseline.
- **State:** **proved** (tests `host_own_traffic_excludes_stalls_and_short_drops`, `a33_own_traffic_on_both_paths_is_observer`). The router advice does not read it: **not built**. The other half of the pair is wrong: H33.

### H5. Cross-Device Antenna / Adapter Bias in Multi-Room `Compare`
- **What happens:** Stationary anchor (internal PCB antenna or USB dongle) reads `−58 dBm` at a spot while a laptop reads `−66 dBm` right beside it; comparing Bedroom 2 (`laptop`) vs Kitchen (`anchor`) conflates room attenuation with hardware sensitivity difference.
- **Signals:**
  - Co-located session (`linkwatch calibrate --pair`): both devices sit side by side for 12 minutes and change places after 5. The result is an offset of signal and router RTT with its error. No clock offset: a round trip cannot show it.
- **Mapping:** `compare` and the support pack show the offset next to the raw numbers. They do not correct a number.
- **State:** **not built** (spec: [measurer-quality.md](design/measurer-quality.md) §5.4; there is no `calibrate --pair`, and `compare` reads no offsets).

### H6. External OS / NetworkManager Background Scan While Internal Scan Is Off
- **What happens:** User disables `linkwatch` active scans (`scan_s = 0`) to avoid disruption, but `NetworkManager` / `wpa_supplicant` still runs off-channel scans every 2–5 minutes causing 1–3 s Wi-Fi spikes.
- **Signals:**
  - Listen continuously to `nl80211` `NL80211_MCGRP_SCAN` multicast events (`CMD_TRIGGER_SCAN` / `CMD_NEW_SCAN_RESULTS`) regardless of who triggered the scan.
- **Mapping:** Flag sample `scan_active = true` whenever *any* process triggers an off-channel scan on that radio.
- **State:** **proved** (task 0220 part a; tests in `crates/lw-run/src/tick/scan_external_tests.rs`). The parser and the state machine (`wifi/scan_listen.rs`: the first start within 2 s of our own trigger is ours, any other start is external, also a later one in the same 2 s; a trigger that the kernel refused, or that found another scan running, makes no start ours; a lost end clears after 15 s) feed the tick through the listener task `scan_events` (`lw-run/src/wifi_tasks/scan_events.rs`, also with `scan_s = 0`). `scan_active` marks any scan on the interface in the tick; `Sample.scan_external` is `true` for a scan by another program, `false` for none or ours, and missing when unknown (no listener, a cable path, older sessions). Limit: firmware-offloaded background scans send no event. A scan while the link is already lost does not hide the outage (test `external_scans_while_the_wifi_link_is_lost_do_not_hide_the_outage`). **Not built** (task 0600 step 1): the text of the incident says "own Wi-Fi scan" also for a scan of another program; the evidence text "a scan by another program" and its advice (turn off `bgscan`, lock the BSSID).

### H7. Active VPN, Split Tunnel, or Policy Routing Distorting RTT / DNS / `isp_hop`
- **What happens:** Tailscale exit node, WireGuard, or corporate VPN is enabled on a roaming laptop probe; ICMP to `isp_hop` routes differently from TCP/DNS, inflating `net_rtt` and hiding real gateway drops.
- **Signals:**
  - Inspect routing tables / active virtual interfaces (`tun*`, `wg*`, `tailscale*`, `ppp*`, `utun*`) + check `SO_BINDTODEVICE` / source-IP egress vs `ip route get 1.1.1.1`.
- **Mapping:** `check` warns about an active tunnel. The probes are bound to the interface, so a tunnel does not carry them: no blind, no lower trust and no lower readiness (decision in [feature-interaction.md](design/feature-interaction.md); the blind M7 and `t_vpn` were removed).
- **State:** the warning is **proved** (test `the_vpn_line_names_the_tunnel_that_has_the_default_route`). `HostSample.tunnel_up`, `vpn_default_route` and the alerts `vpn_up` / `vpn_down` are recorded (task 0219 part a, test `power_alerts_come_on_a_change_only`). No rule reads them.

### H8. Per-Interface `rp_filter` / ARP Flux Asymmetry on Dual-Path Probes
- **What happens:** `/proc/sys/net/ipv4/conf/all/rp_filter` is `2`, but `/proc/sys/net/ipv4/conf/wlo1/rp_filter` is `1` (Linux uses `max(all, dev)`!). Reverse-path filtering silently drops replies on the secondary Wi-Fi interface when both share a subnet.
- **Signals:**
  - Read **both** `all/*` and per-interface `<if>/{rp_filter,arp_ignore,arp_announce}` in `check`.
  - The path proof of `check --deep` sends 5 echoes out of one interface, then out of the next one. `rx_packets` of that interface must grow by at least the number of replies.
- **Mapping:** Catch `B11` before running a 24 h dual-path test instead of discovering later that "Wi-Fi never saw traffic".
- **State:** `check` is **proved** (tests `rp_filter_uses_max_of_all_and_dev`, `fs_b11_*`). The path proof (`crates/lw-check/src/deep.rs`) is **code only**: the one test has no reply, and no test has a reply on the wrong interface.

### H9. Faulty Ethernet Patch Cable, Negotiation Drop, or NIC CRC Errors
- **What happens:** The "reference Ethernet anchor" suffers micro-drops because of a loose RJ45 latch, corroded wall jack, or `1000 -> 100 Half-Duplex` renegotiation, falsely turning Wi-Fi-only issues or healthy lines into `RouterProblem` / `WiredProblem`.
- **Signals:**
  - `/sys/class/net/<if>/speed`, `/sys/class/net/<if>/duplex`.
  - Deltas of `rx_crc_errors`, `rx_frame_errors`, `tx_aborted_errors`, `rx_dropped` per minute.
- **Mapping:** If `rx_crc_errors > 0` or duplex != `full` or speed drops during outages -> name the cable or the network card, not the router or the line.
- **State:** `check` is **proved** (tests `wired_half_duplex_and_crc`, `an_absent_error_count_is_not_zero`). During a run the mapping is **wrong**: the counters are recorded each 10 s (`crates/lw-run/src/counters_task.rs`), but the analyzer skips the record, and no code gives `wired_cable_or_nic_error`. A cable that loses carrier is a `network` incident with cause `carrier_loss` (test `a31_carrier_loss_on_cable`). Beside a good Wi-Fi the headline names the cable or the port. With a cable only, nothing points at the cable. Task 0221.

### H10. Running NTP Daemon Directory Exists While Kernel Clock Is Unsynced (`STA_UNSYNC`)
- **What happens:** the directory of an NTP daemon exists, although `chronyd` lost upstream NTP reachability (e.g. during ISP outage or firewall block) and drifted 12 seconds.
- **Signals:**
  - `chronyd` answers on its local command port. `systemd-timesyncd` leaves a marker file after a synchronisation. The kernel bit `STA_UNSYNC` is not read.
  - Passive cross-check in `compare`: compute time offset `dt` across co-located shared outages when clock trust is `Uncertain`.
- **Mapping:** Accurate `clock_synced` truthfulness in `SessionMeta` + automatic offset warning in `compare` / `support_report`.
- **State:** **proved** for "unknown is not synchronised" (`crates/lw-sense/src/host/clock.rs`, test `an_unreadable_ntp_state_is_unknown_not_synced`): chrony is asked, another daemon gives unknown, no daemon gives false. Limit, **code only**: the timesyncd marker stays after the synchronisation is lost, so `clock_synced` can stay true. The Observer Trust Score gives no reason when the state is unknown.

### H11. Slow Storage `fsync` Blocking or Memory Swap Thrashing
- **What happens:** Cheap/aging SD card on SBC stalls `fsync` for 2–4 s during heavy logs or memory swaps, delaying async tasks or dropping store queue records (`DroppedRecords`).
- **Signals:**
  - Writer `fsync` duration histogram (warn when `fsync_ms > 500 ms`), `/proc/vmstat` `pgmajfault` delta, `/proc/pressure/io`.
- **Mapping:** Distinct `host_io_stall` note vs network outage; recommend `storage.compress_old` / faster media.
- **State:** **not built**. The run records PSI stall time, swap and out-of-memory kills each 10 s, but no rule reads them and nothing measures `fsync`. A stall that makes a tick late is H1.

### H12. Power Cable Unplugged / Laptop Switching Power Profiles Mid-Run
- **What happens:** Someone unplugs a laptop probe; GNOME/TLP/power-profiles-daemon immediately enables `wifi.powersave = 3`, ASPM PCIe sleep, and CPU frequency capping mid-session.
- **Signals:**
  - Poll `/sys/class/power_supply/{AC,ACAD,ADP*}/online` alongside `power_save` changes.
- **Mapping:** Emit `EventKind::HostAlert { alert: "ac_power_lost", ... }` correlated with `power_save` activation so sudden overnight latency jumps are explained cleanly.
- **State:** collect **proved** (task 0219 part a, test `power_alerts_come_on_a_change_only`). The suspect `PowerChange` (15 s, one line) is **not built** (task 0600 step 2). Running on battery gives no lower trust: `t_on_battery` was removed ([feature-interaction.md](design/feature-interaction.md) X7).

### H13. Two Network Managers on One Interface
- **What happens:** `NetworkManager`, `systemd-networkd`, `dhcpcd` or `connman` run together. Each re-applies routes or renews DHCP on its own schedule and causes 2–5 s gaps.
- **Signals:** process names in `/proc/*/comm`.
- **Mapping:** `check` warns `network managers` when two or more managers run (`dhclient` started by NetworkManager is not a conflict).
- **State:** **proved** (test `two_network_managers_warn`). During a run the manager signals are recorded (task 0426); no rule reads them.

### H14. Local DNS Resolvers, Proxies and DNS Interception
- **What happens:** `systemd-resolved`, `dnsmasq`, `AdGuardHome`, `Pi-hole`, `dnscrypt-proxy` or a DoH/DoT client answer from a local cache or redirect port 53 with `nftables`. A slow or broken local resolver looks like `DnsDown`.
- **Signals:** `/etc/resolv.conf` points to `127.0.0.53` / `127.0.0.1`; listener on `:53` in `/proc/net/udp`; `nat` rules on port 53.
- **Mapping:** `check` item `dns resolver` warns when resolv.conf has only a local resolver and no upstream list (no systemd-resolved upstream file, no `[targets] dns_servers`). The probe asks the router, the provider's servers and public servers in turn (task 0224); the cause `dns_router`, `dns_provider` or `dns_all` names the class that failed. A local resolver on the host is not asked: the probe sends its query to the server address directly. Future: name "local resolver failed" on the host.
- **State:** **proved** (test `local_resolver_without_upstream_warns`).

### H15. Host Firewall, `nf_conntrack` and Container Networks
- **What happens:** `Docker`, `Podman`, `libvirt`, `ufw`/`nftables` or `fail2ban` add tables, policy routes (`ip rule`) and NAT. A full `nf_conntrack` table drops new flows silently inside the host kernel.
- **Signals:** `/proc/sys/net/netfilter/nf_conntrack_{count,max}`; bridges `docker*`, `br-*`, `virbr*`, `veth*` in `/sys/class/net`.
- **Mapping:** `check` item `conntrack`: Warn at ≥ 70 %, Fail at ≥ 90 %, lists container bridges. The run stores `conntrack_count` and `conntrack_max` each 60 s (task 0683).
- **State:** `check` is **proved** (test `conntrack_levels_and_bridges`). For a table that fills during a run, the collection is built; the analysis is **not built**.

### H16. Packet-Rate Storms from Background Programs
- **What happens:** torrent/DHT, `Syncthing`, `Nextcloud`, `unattended-upgrades`, `snapd` or CI runners send thousands of small packets per second. The byte rate stays at 2–3 Mbit/s (below the H4 limit), but Wi-Fi airtime and conntrack fill up.
- **Signals:** `rx_packets + tx_packets` delta per tick (PPS) next to the byte delta.
- **Mapping:** `Sample.pkt_delta` (rx+tx packets per tick); the analyzer treats ≥ 2000 packets/s (`Opts::self_traffic_pps`) like the H4 byte limit.
- **State:** **proved** (test `small_packet_storm_counts_as_host_traffic`).

### H17. Bluetooth on a Combo Wi-Fi + BT Card
- **What happens:** On 2.4 GHz, Wi-Fi and Bluetooth share one antenna. An active BT scan or headset adds 50–150 ms RTT spikes.
- **Signals:** `/sys/class/rfkill/*/{type,soft,hard}`; Wi-Fi frequency < 3000 MHz.
- **Mapping:** `check` warns `bluetooth` when BT is on and Wi-Fi uses 2.4 GHz.
- **State:** **proved** (test `rfkill_bluetooth_and_blocked_wlan`). `check` only: during a run no rule reads it.

### H18. Wrong Regulatory Domain (`country 00`) and DFS Channels
- **What happens:** Without a country code, the driver limits TX power and forbids active transmission on some 5 GHz channels. The client cannot reach the router well even with a good RSSI.
- **Signals:** `NL80211_CMD_GET_REG` (`alpha2 == "00"`); TX power in the station info.
- **Mapping:** `check` item `wifi country <if>` (`CMD_GET_REG`, per wiphy for self-managed drivers) warns on `00`.
- **State:** **code only** (`crates/lw-check/src/preflight_wifi.rs`, `country_and_scan`; the fake radio of the tests gives no country).

### H19. MAC Address Randomization
- **What happens:** NetworkManager `cloned-mac-address = random/stable` changes the MAC. The router then resets DHCP/ARP state and counts extra devices.
- **Signals:** `/sys/class/net/<if>/addr_assign_type == 1`.
- **Mapping:** `check` warns `mac <if>`.
- **State:** **proved** (test `random_mac_small_mtu_and_tunnels`).

### H20. PCIe ASPM, Runtime PM, Ethernet EEE
- **What happens:** Even with `iw power_save off`, PCIe link power states (`pcie_aspm`), runtime PM (`device/power/control = auto`), driver sleep states or Energy-Efficient Ethernet (802.3az) add jitter and micro-drops.
- **Signals:** `/sys/class/net/<if>/device/power/control`, `/sys/module/pcie_aspm/parameters/policy`; EEE needs the `ethtool` ioctl.
- **Mapping:** `check` item `bus power <if>` warns on `auto` (USB and PCIe) and shows the ASPM policy.
- **State:** **proved** (tests `usb_autosuspend_warns`, `aspm_policy_is_bracketed_word`). EEE is **not built**.

### H21. Small MTU / Path-MTU Black Hole, Broken IPv6, Equal Route Metrics
- **What happens:** Small ICMP probes pass, but large TCP/DNS packets are lost. Two default routes with the same metric let the kernel move traffic between interfaces during a test.
- **Signals:** `/sys/class/net/<if>/mtu`; default routes with equal metric in `/proc/net/route`; optional DF ping with 1472 bytes in `check --deep`.
- **Mapping:** `check` warns `mtu <if>` when MTU < 1500 and `default routes` when two default routes have the same metric. The DF probe runs at the level `deep` only and no rule reads it; the finding is **future** ([measurer-quality.md](design/measurer-quality.md) §6.4).
- **State:** **proved** for the two warnings (tests `random_mac_small_mtu_and_tunnels`, `equal_default_route_metrics_warn`). The finding of the DF probe is **not built** (task 0645).

### H22. Client Background Scan / Aggressive Roaming
- **What happens:** `wpa_supplicant` `bgscan` or `iwd` roaming makes the client jump between 2.4 and 5 GHz below about −65 dBm. It looks like an unstable Wi-Fi.
- **Signals:** nl80211 roam events (`CMD_ROAM`, or `CMD_CONNECT` to another AP; recorded at once) with the same SSID and no AP deauth; `bgscan` in the `wpa_supplicant` config.
- **Mapping:** already partly visible as roams; future: tag client-initiated roams as `Observer`.
- **State:** **not built**. A roam is recorded and is a hint in the incident (test `a23_roam_is_only_a_hint`). It is never a host cause.

### H23. Software `rfkill`, Power Tools and Memory Limits
- **What happens:** A soft `rfkill` (airplane mode, `tlp`) turns the radio off; `systemd-oomd` or a tight `MemoryMax` kills or stalls the monitor.
- **Signals:** `/sys/class/rfkill/*/soft`; `HostAlert low_memory`; cgroup `memory.events`.
- **Mapping:** `check` fails `rfkill wlan` when the Wi-Fi radio is blocked.
- **State:** **proved** for `check` (test `rfkill_bluetooth_and_blocked_wlan`). A radio that goes off during a run: H25. Low memory that lasts: H29.

### H24. USB 3.0 Radio Noise near the 2.4 GHz Antenna
- **What happens:** A USB 3.0 disk or hub next to the Wi-Fi antenna raises the 2.4 GHz noise floor by 10–20 dB.
- **Signals:** survey noise (`NL80211_SURVEY_INFO_NOISE`) higher than on other channels, only when the driver gives a real value (`mt7921e` gives none, `rtw89` can give a constant); USB 3 devices in `/sys/bus/usb/devices/*/speed == 5000`.
- **Mapping:** future: note in `check` when a USB 3 device is present and Wi-Fi uses 2.4 GHz.
- **State:** **not built**.

### H25. A Person Turns Wi-Fi Off or Selects Another Network
- **What happens:** Airplane mode, the Wi-Fi switch or another network in the menu. The cable stays good. Laptop, Wi-Fi only or both.
- **What linkwatch sees:** `wifi_disconnect` with `by_ap = false`, reason 3; the `rfkill` state in the next `counters` record.
- **Right answer:** the host ended the connection. No network incident.
- **Plausible wrong answer:** "Wi-Fi problem".
- **State:** **wrong**. Trial: Wi-Fi out for 20 s with this event at the first second, cable good: `wifi_problem`, `network`, `medium`, trust `clean`. The words "by client" are only in the context (`crates/lw-core/src/analyze/stages/context.rs`); no suspect reads `by_ap = false` or `rfkill`.

### H26. The Client Ends the Connection because the Access Point Is Silent
- **What happens:** The access point dies. The driver or `wpa_supplicant` gives up and sends the disconnect itself. Pair of H25.
- **What linkwatch sees:** also `by_ap = false`, but probes failed before it, or beacons were lost.
- **Right answer:** network. "By client" alone is no proof of a person.
- **Plausible wrong answer:** after a simple correction of H25: "this computer turned Wi-Fi off".
- **State:** **code only** (right today, because no rule reads the field). A correction of H25 needs this row as its control.

### H27. A Dock or USB Hub Resets the Wi-Fi and the Cable Adapter Together
- **What happens:** Both adapters are on one hub. The hub loses power for some seconds. Laptop or small board.
- **What linkwatch sees:** `driver_reset` with `cause: gone` for both interfaces in the same tick; both paths fail.
- **Right answer:** host. Two paths do not confirm each other when both adapters went away.
- **Plausible wrong answer:** "All paths fail: router problem".
- **State:** **wrong**. Trial: both paths out for 6 s, both `gone` in the first second: `router_problem`, `host_and_network`, `high`, 1 network incident. Each failing path contradicts the reset of the other one (`crates/lw-core/src/analyze/attribution/network.rs`, `contradicts`).

### H28. The Router Restarts, and One Adapter Resets because of It
- **What happens:** Both links go down. The driver of one adapter restarts at the loss of the link. Pair of H27.
- **What linkwatch sees:** both paths fail; `driver_reset` for one interface only, or later than 1.5 ticks.
- **Right answer:** network. The reset is a consequence.
- **Plausible wrong answer:** "the adapter of this computer reset".
- **State:** **proved** for the late reset (test `a_dongle_pulled_during_a_real_outage_does_not_take_the_blame`); **code only** for a reset in the first tick. A correction of H27 must ask for a reset of *each* failed path.

### H29. Low Memory that Lasts
- **What happens:** A small board has 97 % of its memory in use for hours. Swap stalls the probes again and again.
- **What linkwatch sees:** one `low_memory` alert at the start of the condition; `mem_used_pct` in each host sample.
- **Right answer:** a weak host suspect in each outage while the memory is full.
- **Plausible wrong answer:** the first outage is the host, and each later one is the network.
- **State:** **wrong**. Trial: all samples at 97 %, Wi-Fi out for 10 s, cable good. 20 s after the alert: `observer_likely`. 120 s after it: `network`, `medium`, trust `clean`. The alert comes on the change only (`crates/lw-sense/src/host.rs`), and the analyzer reads the alert, not the samples.

### H30. A Host with a Lasting Weak Condition and a Real Outage
- **What happens:** Memory is full or the board is hot for the whole night, and the access point fails for 5 minutes. Pair of H29 and H38.
- **What linkwatch sees:** the weak condition is near each outage, also near the real one.
- **Right answer:** at most 15 s for the host; the rest is network.
- **Plausible wrong answer:** the condition explains the night.
- **State:** **proved** for the limit of 15 s (tests `a18_low_memory_explains_at_most_15s`, `a20_weak_hint_does_not_outweigh_two_failing_paths`). Limit: a real outage of up to 15 s on one path then reads `observer_likely`.

### H31. The Clock Is Corrected when the Line Returns
- **What happens:** The line is cut for 5 s. NTP answers again and steps the clock by 3 s.
- **What linkwatch sees:** both paths fail behind the router; `clock_jump` at the end of the outage.
- **Right answer:** network. The step came after the fault and moved no probe: probe times use the monotonic clock.
- **Plausible wrong answer:** the clock step explains the outage.
- **State:** **wrong**, and it hides a real outage. Trial: both paths `wan_down` for 5 s, step of 3 s at the end: `observer_confirmed` on both paths, 0 network incidents. Row A28 of [INCIDENT-ATTRIBUTION.md](INCIDENT-ATTRIBUTION.md) asks for this result, so the correction is a decision, not only a repair. A step explains at most 5 s.

### H32. The Wall Clock Steps Inside an Outage
- **What happens:** A small board without a clock battery gets the time during an outage: 10 minutes back or 1 hour forward.
- **What linkwatch sees:** record times that go back or jump; `mono_ns` that goes on.
- **Right answer:** one outage with its true length.
- **Plausible wrong answer:** two outages, or a length from the wall clock.
- **State:** **wrong**. Trial: both paths out for 6 s, step in the middle. 10 minutes back: one episode of 1 s. 1 hour forward: two episodes of 3 s, the second one is `observer_confirmed`.

### H33. The Line Fails Right after a Large Download
- **What happens:** This computer downloads. The line is cut, so the download stops too. One path. Pair of H4.
- **What linkwatch sees:** own traffic up to the last good second, none in the outage.
- **Right answer:** not known, or network with low confidence. The load ended before most of the outage.
- **Plausible wrong answer:** "own traffic filled the link".
- **State:** **wrong**, and it hides a real outage. Trial: 40 s at 40 Mbit/s, then `wan_down` for 10 s: `observer_confirmed`. The result is the same up to 12 s; from 13 s it is `host_and_network`. With an idle second path that fails too, it is a network incident.

### H34. The Host Reader Reads Nothing
- **What happens:** A container, a restricted service or another platform gives no CPU, memory, temperature or clock state.
- **What linkwatch sees:** host samples without values, or no host samples.
- **Right answer:** "the state of this computer is not known". Unknown never looks good.
- **Plausible wrong answer:** a healthy host, so the network is guilty.
- **State:** **wrong**. Trial: one path out for 10 s. No host sample: origin `unknown`. Host samples with no value: origin `network`, because `origin_of` counts samples, not values (`crates/lw-core/src/analyze/stages/facts.rs`). The trust is `clean` in both cases.

### H35. A Suspend of Two Seconds or Less
- **What happens:** A laptop sleeps for 1 to 2 s (lid, short dark wake). The Wi-Fi then needs 3 to 5 s to connect.
- **What linkwatch sees:** no `suspend_gap` (the limit is 2 s, `CLOCK_STEP_S`), no late tick (the monotonic clock stood still), then a Wi-Fi outage.
- **Right answer:** host.
- **Plausible wrong answer:** a Wi-Fi drop.
- **State:** **code only**: the code gives no host sign, so the network gets the blame. Not tried. The pair, a short suspend inside a real long outage, is **proved** (test `a_short_suspend_inside_a_long_outage_hides_neither_part`).

### H36. A Virtual Machine that Is Paused or Gets No CPU
- **What happens:** The hypervisor pauses the guest (snapshot, move to another machine) or gives its CPU to others.
- **What linkwatch sees:** late ticks if the guest clock goes on. If it stands still: only a clock step after it. Stolen time counts as CPU use of the guest (`parse_proc_stat`).
- **Right answer:** host.
- **Plausible wrong answer:** network, or "this computer has too much work" when another machine has it.
- **State:** late ticks **proved** (H1); stolen time is stored as `cpu_steal_pct` (0684), and no analysis reads it. The clocks in a pause were not checked.

### H37. A Container or Virtual Machine behind a Virtual Bridge
- **What happens:** linkwatch runs in a container with its own network, or in a machine with NAT.
- **What linkwatch sees:** automatic mode finds no path for a `veth` interface (it has no `device`). If the configuration names one, its gateway is the bridge of the host, and this gateway always answers.
- **Right answer:** "the router of the home is not measured". No sentence about the router.
- **Plausible wrong answer:** the real router fails, the "gateway" answers, so the line is guilty.
- **State:** the empty automatic list is **code only** (`crates/lw-sense/src/link/sys.rs`, `physical_names`). The warning is **not built**.

### H38. Heat or a CPU Limit Slows Both Paths Together
- **What happens:** A hot board or a CPU limit delays the probes of Wi-Fi and cable at the same second.
- **What linkwatch sees:** both paths fail; a weak sign (throttling, low memory, few late ticks).
- **Right answer:** not sure. Both paths share the host as they share the router.
- **Plausible wrong answer:** "both paths fail, so it is the network", with high confidence.
- **State:** **wrong** for the confidence. Trial: both paths out for 6 s, `low_memory` 1 s before: `router_problem`, `network_despite_host`, `high`. Row A20 asks for this result, because a real router fault on a warm board looks the same (H30). A second host sign must decide: `host_ms`, PSI or late ticks. Strong late ticks are not affected.

### H39. Another linkwatch or Another Device Fills the Line
- **What happens:** A second linkwatch in the home runs its speed test, or a television loads an update. This host is idle.
- **What linkwatch sees:** delay and loss behind the router; `speedtest_active` is false, own traffic is low.
- **Right answer:** the line is full, not broken. The measurement of another linkwatch is not a fault of the network.
- **Plausible wrong answer:** "problem of the provider", at the same minute of each hour.
- **State:** **not built**. A sample knows only the speed test of its own host. The pair, a real fault during the own speed test, is B8.

### H40. A Driver without Error Counters, Cable Only
- **What happens:** The network card or its driver never fills the error counters. The cable is bad.
- **What linkwatch sees:** the counter is absent (`not_seen`) or always 0; one path that fails.
- **Right answer:** "the cable is not excluded".
- **Plausible wrong answer:** 0 errors, so the cable is good and the router is guilty.
- **State:** **proved** in `check` (test `an_absent_error_count_is_not_zero`). In the report **not built**: no text says that the cable was not judged (tasks 0221, 0629).

### H41. macOS: Sleep and Dark Wake
- **What happens:** A Mac sleeps, or wakes for some seconds in the night without a screen.
- **What linkwatch sees:** `CLOCK_MONOTONIC` runs in sleep on a Mac, so the rule "boot clock minus monotonic clock" would see no sleep ([platform-facts.md](design/platform-facts.md) MF21). A dark wake can be absent from `kern.sleeptime` (MF22).
- **Right answer:** not measured. The first seconds after the wake belong to the host. A real outage that goes on after them is network.
- **Plausible wrong answer:** an outage for the time of the sleep.
- **State:** **not built** (plan, task 0678).

### H42. macOS: App Nap and Joined Timers
- **What happens:** The system delays the timers of a background program to save power.
- **What linkwatch sees:** ticks that start late by a changing time. Below 1.5 periods no flag is set.
- **Right answer:** late ticks are a host condition, and the RTT of these ticks is no evidence. A real outage in on-time ticks stays network.
- **Plausible wrong answer:** a slow network at night.
- **State:** **not built** (plan; whether the service gets these limits is unknown, MF38).

### H43. macOS: No Real MAC Address of the Router
- **What happens:** The system gives a constant placeholder in place of the router MAC (MF19).
- **What linkwatch sees:** the same value in each home and for each router.
- **Right answer:** the MAC is missing. No "same home", no "router did not change".
- **Plausible wrong answer:** two homes are one network, and a changed router is never seen.
- **State:** **proved** for a stored placeholder (task 0648, tests `a_placeholder_router_mac_is_no_change_and_is_not_stored`, `the_hash_of_a_placeholder_mac_is_no_shared_router`). The macOS service is **not built** (plan).

---

## 3. Four Verification, Self-Test & Calibration Mechanisms

### 3.1 `linkwatch check --deep` (about 10 s Active Preflight Self-Test)
Runs the existing `check` **plus** active tests (`crates/lw-check/src/deep.rs`):
1. **Timer:** 100 waits of 20 ms. p99 late by 5 ms: Warn; 20 ms: Fail.
2. **Loopback:** ICMP to `127.0.0.1` at 10 Hz for 2 s. A lost echo or p99 of 2 ms: Warn.
3. **Pressure:** PSI of CPU and IO. 5 %: Warn; 25 %: Fail.
4. **Path proof:** 5 echoes to the gateway for each interface, one interface after the other (H8).

Tests hold the pressure levels and the silent gateway. The limits of the timer, the loopback and the path proof have no test.
The cable, the USB power, the VPN and the clock are lines of `check`, also without `--deep`.

### 3.2 `linkwatch calibrate` (Baseline & Dual-Probe Bias Removal)
- **Single-node (`linkwatch calibrate`):** 60-second idle self-noise baseline -> records host wakeup jitter, gateway RTT and loss, and idle NIC errors. (**Future:** the tests of all signals of this device, [measurer-quality.md](design/measurer-quality.md) §5.3.)
- **Dual-probe co-located (**future**, `linkwatch calibrate --pair`):** each service records a mark in its own session; `compare` finds `ΔRSSI` (dB) and `ΔRTT` (ms) with their errors and keeps them in `<data_dir>/pairs.json`. The devices do not talk to each other (measurer-quality.md §5.4).

### 3.3 Passive Continuous Sentinels (Low-Overhead Inside `monitor` Loop)
| Sentinel | Cost | Feeds Into | State |
|---|---|---|---|
| Late or long tick on the monotonic clock | ~0 CPU | `Sample.overrun` -> `Observer` attribution | built |
| External `nl80211` scan multicast listener (`CMD_TRIGGER_SCAN`) | event-driven | `Sample.scan_active`, `Sample.scan_external` -> `Observer` attribution | built (task 0220 part a) |
| Self background traffic (`rx_delta + tx_delta > 10 Mbps` w/o speedtest) | math on existing counters | calculated by the analyzer -> excludes from idle faults | built |
| NIC physical counters (`rx_crc_errors`, `carrier_changes`, `speed`/`duplex`) | 10 s sysfs read | `check`; `counters` record of a run | recorded; the analyzer does not read it (H9) |
| `AC online` state + kernel `STA_UNSYNC` | 10 s proc/sys read | `HostSample` + session trustworthiness | AC power read **built** (task 0219 part a), its use in the analysis **not built** (H12); clock truth comes from `chronyd`, not `STA_UNSYNC` |

### 3.4 Structured Observer Trust Score
Each analyzed session produces an explicit **Observer Trust Score**:
- `Polluted`: Wi-Fi power save on (or its share unknown) for 5 % of the readings; 1 % late ticks; throttling in 10 % of the host samples.
- `Caution`: 0.1 % late ticks; any throttling; clock not synchronised; 60 s of own heavy traffic; any observer incident; CPU peak of 85 %.
- `Clean`: none of these. It means "no sign", not "healthy": a host that was not read is also `clean` (H34).

NIC errors, a VPN, battery power and an unknown clock state are no inputs. `Polluted` sets the readiness of a support pack to
`Low` (`warn_observer_polluted`, not for power save) and takes the point out of `compare` (M15). The router advice does not read the score.

---

## 4. Phased Implementation Backlog (Prioritized)

| Priority | Item | Mitigates |
|---|---|---|
| **P0** | Per-iface `rp_filter` check (`max(all, dev)`) + NIC CRC/duplex/carrier_changes reading + USB autosuspend check in `check` | H3, H8, H9 |
| **P0** | Passive `mono_ns` tick-slip detector -> auto `overrun`, plus a true clock state (from `chronyd`, not `STA_UNSYNC`; H10) | H1, H10 |
| **P1** | `nl80211` external `CMD_TRIGGER_SCAN` listener + own traffic (`rx_delta + tx_delta`) in `analyze` | H4, H6 |
| **P1** | Observer Trust Score (`Clean | Caution | Polluted`) wired into `analyze::Report` and `support_report` (`lw-router` advice: **future**) | H1–H12 |
| **P2** | `linkwatch check --deep` (timer, loopback, pressure, RX-counter proof for each path) | H1, H7, H8 |
| **P3** | `linkwatch calibrate` (single baseline + co-located two-probe `ΔRSSI` / `ΔRTT`, no clock offset; spec: design/measurer-quality.md) | H5, H10 |

### Status (2026-12-23)
- **Open, most dangerous first:** H25, H27, H3 (task 0659), H29, H2 (task 0600), H34 blame the network for a host fault. H31, H33, H32 hide or change a real outage. H38 is too sure.
- **Done:** per-interface `rp_filter` (`max(all, dev)`), cable speed/duplex and NIC CRC/frame errors, USB/PCIe power control, VPN/tunnel interfaces, conntrack fill, network managers, rfkill/Bluetooth, random MAC, MTU (`crates/lw-check/src/host.rs`, part of `linkwatch check`).
- **Done:** host's own traffic (H4): ticks with rx+tx above 10 Mbit/s outside the speed test (`Opts::self_traffic_bps`) do not count as stalls; short unconfirmed drops in that time are `Observer` incidents; `IfaceReport.self_traffic_s` / `self_traffic_stalls` and the `o_self_traffic` finding.
- **Done:** packet rate (H16): `Sample.pkt_delta`, limit 2000 packets/s.
- **Done:** Wi-Fi country (H18) in `check`; default-route metrics (H21) and local resolver (H14).
- **Done:** Observer Trust Score (3.4): `Report.observer_trust` (`clean | caution | polluted` + translatable reasons `t_*`), shown in the Markdown report and as a KPI tile in the web report; a `polluted` session (other than power-save, which has its own warning) sets support-pack readiness to `Low` with `warn_observer_polluted`.
  - The limits are in 3.4.
- **Done:** clock truth (H10) without `unsafe`: `host::chrony_tracking()` asks `chronyd` on its read-only UDP command port (127.0.0.1:323, `REQ_TRACKING`); `check` shows stratum, offset and max error, and `HostSample.clock_synced` is false when chrony runs but is not synchronized. systemd-timesyncd keeps its `synchronized` marker file.
- **Done:** `linkwatch check --deep` (`crates/lw-check/src/deep.rs`, about 10 s): timer wake-up jitter (100 x 20 ms), loopback ICMP RTT, PSI CPU/IO pressure, and per-interface path proof (5 echoes to the gateway; the interface's `rx_packets` must grow by at least the number of replies). Limit: on a busy interface other traffic can hide a reply that went to the other path, so the proof is strong only when it fails.
- **Done:** `linkwatch calibrate [--seconds 60]` (single node): gateway RTT p50/p95/p99, loss and NIC error delta per interface at 5 Hz, plus timer jitter; written to `<data_dir>/calibration.json`. The file is informational: nothing reads it yet (`analyze`, `compare` and `support_report` ignore it).
- **Open** (spec: [measurer-quality.md](design/measurer-quality.md)): dual-probe calibration (`calibrate --pair`: ΔRSSI, ΔRTT), the tests of the own signals, and the finding of the DF large-packet probe (H21).
