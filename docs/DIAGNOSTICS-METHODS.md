# Network diagnostic methods in linkwatch

Status: history. This is the plan of 2026-12-03 and nobody keeps its column "Status" and section 10 up to date.
What linkwatch collects now, and which open task adds the rest: [collection-inventory.md](design/collection-inventory.md).
The page lists the network diagnostic methods that a home-connection monitor can use, and why some are not planned. Tasks are
files in [tasks/](../tasks/README.md) (ids 0219-0234). Rules for new work:
[CONTRACTS.md](CONTRACTS.md), [ARCHITECTURE.md](ARCHITECTURE.md) §3.0, AGENTS.md "Hit every surface".
Dropped task ids in this file: 0230 is now 0670 to 0674 (proof: 0755); 0231 is now 0674 and 0675 (proof: 0755); 0229 is part of 0221; 0232 is postponed.

## How to read the tables

- **No router** / **With router**: the method works without router access, or needs a router or
  modem password, an SNMP community or an open API.
- **Possible**: `yes`, `partly` (with the limit in "How"), `no`.
- **Status**: `done` with the evidence path, a task id, or `not planned` with the reason.
- **Core** tasks (p2) improve verdict accuracy or close an observer blind spot. **Peripheral**
  tasks (p3) are frozen until after release 0.14.0 (task 0133, ROADMAP "Before 1.0").
- Scenario ids: `FS` = [FAILURE-SCENARIOS.md](FAILURE-SCENARIOS.md), `IA` =
  [INCIDENT-ATTRIBUTION.md](INCIDENT-ATTRIBUTION.md) §7 and §10, `H` =
  [HOST-ISOLATION-SCENARIOS.md](HOST-ISOLATION-SCENARIOS.md).

Project limits that every method must respect: pure Rust and no subprocesses (no `ethtool`,
`traceroute` or `iw` binaries: netlink, nl80211, sockets, `/sys`, `/proc` only), explicit timeouts,
low load on the measuring host, the capabilities of `deploy/linkwatch.service` (only
`CAP_NET_ADMIN`; address families `AF_INET`, `AF_INET6`, `AF_NETLINK`, `AF_UNIX`), and no private
data in the repository (synthetic fixtures, RFC 5737 and RFC 3849 addresses).

## 1. Observer host

| Method | No router | With router | Possible | How | Status |
|---|---|---|---|---|---|
| CPU, load, memory, temperature, throttling, undervoltage | yes | - | yes | `/proc/stat`, `/proc/meminfo`, thermal and hwmon, Pi `get_throttled` | done: `crates/lw-sense/src/host.rs`; suspects `throttling`, `low_memory` |
| Late ticks (scheduler stalls) | yes | - | yes | tick wake-up time against the monotonic clock | done: `Sample.overrun`, suspect `overrun` (FS B4) |
| Suspend and clock steps | yes | - | yes | monotonic against wall clock; boot id | done: `SuspendGap`, `ClockJump` (FS B6, B12) |
| Clock synchronization truth | yes | - | yes | chrony read-only UDP `REQ_TRACKING`; timesyncd marker | done: `host::chrony_tracking` (H10) |
| Own traffic (bytes and packets) | yes | - | yes | rx/tx byte and packet deltas per tick | done: suspect `self_traffic`, `Sample.pkt_delta` (H4, H16) |
| Wi-Fi power save | yes | - | yes | `NL80211_CMD_GET_POWER_SAVE` | done: suspect `power_save`, blind M4 (FS B2) |
| Driver reset that changes the ifindex | yes | - | yes | `/sys/class/net/<if>/ifindex` change | done: `HostAlert driver_reset` (FS B1) |
| Driver reset with the same ifindex | yes | - | partly | `/sys/class/devcoredump`, carrier changes without AP deauth | 0220 (core) |
| Scans by other programs | yes | - | partly | nl80211 multicast group `scan` | 0220 (core) |
| Power source and power profile | yes | - | partly | `/sys/class/power_supply`, `platform_profile`; no Pi support | 0219 (core) |
| VPN carries the probes, per session | yes | - | partly | tunnel interfaces and default route in `/sys`, `/proc/net/route` | `check` done (`crates/lw-check/src/host.rs`); per session 0219 (core, M7) |
| Pressure, timer jitter, loopback RTT | yes | - | yes | PSI `/proc/pressure/*`, 20 ms timers, loopback echo | done: `crates/lw-check/src/deep.rs` |
| Path independence (rp_filter, ARP flux) | yes | - | yes | sysctls and per-interface rx counters during echoes | done: `check`, `check --deep` (FS B11, H8) |
| Host configuration checks | yes | - | yes | network managers, rfkill, Bluetooth, random MAC, Wi-Fi country, MTU, route metrics, local resolver, conntrack | done: `crates/lw-check/src/host.rs` (H13-H23) |
| Observer Trust score | yes | - | yes | late ticks, throttling, power save, clock, own traffic | done: `crates/lw-core/src/analyze/stages/observer.rs` |
| Antenna imbalance of the monitor | yes | - | partly | `NL80211_STA_INFO_CHAIN_SIGNAL` per antenna | values stored; limit 15 dB over 6 h: [measurer-quality.md](design/measurer-quality.md) §4 (spec 0639), not built |
| Tests of the own signals (range, contradiction, frozen value, stuck counter) | yes | - | yes | the stored readings, one list of tests for all signals | spec 0639, not built |
| Kernel time stamps of the own probes (host part of the RTT) | yes | - | yes | `SO_TIMESTAMPING` with `TX_SCHED` and `RX_SOFTWARE`; no capability; adapter, driver and air stay unknown | accepted 2026-12-22, spec 0639 §6.2, not built |
| USB 3 noise near a 2.4 GHz antenna (H24) | yes | - | partly | USB device speed in `/sys/bus/usb` and survey noise | not planned now: rare; a `check` note can come later |
| Two co-located monitors (calibration, H5) | yes | - | yes | `calibrate --pair`: a mark in both sessions, `compare` finds the offset | spec 0639 §5.4, not built |
| Load between two own devices (how much the home carries, which end is the limit) | yes | - | yes | TCP in both directions with the receiver's byte count | spec: [load-and-pair-tests.md](design/load-and-pair-tests.md), 0708 to 0716, not built |

## 2. Ethernet

| Method | No router | With router | Possible | How | Status |
|---|---|---|---|---|---|
| Carrier loss | yes | - | yes | `LinkChange` events | done: cause `carrier_loss` (IA A31) |
| Speed, duplex, CRC and frame errors (once, since boot) | yes | - | yes | `/sys/class/net/<if>/{speed,duplex,statistics/*}` | done: `check` (H9) |
| Error deltas, flaps, downshift, EEE, link-down reason | yes | - | partly | sysfs deltas; ethtool netlink `LINKMODES_GET`, `EEE_GET`, `LINKSTATE_GET`, `STATS_GET`; driver support varies | 0221 (core) |
| Cable test (pair status, fault distance) | yes | - | partly | ethtool netlink `CABLE_TEST_ACT`; drops the link; PHY support varies; `check --deep` only | 0229 (peripheral) |
| Router switch port counters | - | yes | yes | SNMP IF-MIB `ifInErrors` | done on demand: `crates/lw-router/src/audit.rs` |
| Powerline or MoCA adapter drops | - | - | no | the Ethernet link stays up; no adapter API in pure Rust | not planned: no data source |

## 3. Wi-Fi radio

| Method | No router | With router | Possible | How | Status |
|---|---|---|---|---|---|
| Signal, bitrate, retries, failed tx, beacon loss | yes | - | yes | `NL80211_CMD_GET_STATION` | done: `crates/lw-sense/src/wifi/`; cause `weak_signal` |
| MCS, NSS, width, expected throughput, rate collapse | yes | - | partly | nested `nl80211_rate_info`, `STA_INFO_EXPECTED_THROUGHPUT`; driver support varies | 0223 (core) |
| Beacon loss and failed tx as incident causes | yes | - | yes | deltas in the incident window | 0223 (core) |
| Channel busy time | yes | - | yes | `NL80211_CMD_GET_SURVEY` | done: cause `busy_channel`, masking M1 |
| Neighbour networks, co-channel | yes | - | yes | own scan, cached results | done: scan report (FS A12) |
| Roam, channel switch, disconnect with reason | yes | - | yes | nl80211 `mlme` multicast | done: causes `roam`, `channel_switch`, `ap_disconnect` (FS A10, A11, A13) |
| Reason-code classes (inactivity, AP busy, steering, auth) | yes | - | partly | reason code table; APs use codes loosely | 0223 (core) |
| Evil twin (same SSID, other BSSID) | yes | - | yes | scan report | done: `crates/lw-security/src/lib.rs` |
| Regulatory domain | yes | - | yes | `NL80211_CMD_GET_REG` | done: `check` (H18) |
| AP-side view of the monitor (uplink signal, AP logs) | - | yes | partly | router adapters | 0233 (peripheral) |
| Spectrum analysis (non-Wi-Fi interference) | - | - | no | needs special hardware or debugfs spectral scan on a few chips, as root | not planned: hardware and root |
| Monitor-mode frame capture | - | - | no | needs `CAP_NET_RAW`, `AF_PACKET`; heavy; changes the adapter (power saving off on `mt7921e`); beside a connection: not tried | trial first: task 0559, facts in spec 0639 §7.3. A capture of all packets is refused (owner 2026-12-22) |

## 4. LAN

| Method | No router | With router | Possible | How | Status |
|---|---|---|---|---|---|
| Device count | yes | - | yes | ICMP sweep plus neighbour table; hashed MACs | done: `crates/lw-sense/src/lan.rs` |
| Gateway MAC change, rogue DHCP or gateway | yes | - | yes | ARP table, lease server | done: `crates/lw-security/src/lib.rs` (FS A15, A16) |
| DHCP failure | yes | - | yes | `no_ip` episodes | done: cause `dhcp` (IA A27) |
| DHCP time to address | yes | - | yes | carrier up to first address, from samples | 0230 (peripheral) |
| DHCP server reply time | yes | - | partly | needs a DHCP client socket | not planned: little value over time to address |
| IPv6 duplicate address (DAD) | yes | - | yes | `IFA_F_DADFAILED` in `/proc/net/if_inet6` | 0230 (peripheral) |
| IPv4 address conflict | yes | - | partly | ARP from another MAC for our address; needs `AF_PACKET` and `CAP_NET_RAW` | not planned by default: new capability and service change |
| Rogue IPv6 router advertisement | yes | - | yes | rtnetlink route dump (`RTPROT_RA`), `RTNLGRP_ND_USEROPT` | 0230 (peripheral) |
| Broadcast or multicast storm | yes | - | partly | rx packet rate; today mixed into own-traffic packet rate | not planned now: rare; note the risk in H16 |

## 5. Router

| Method | No router | With router | Possible | How | Status |
|---|---|---|---|---|---|
| Uptime, reboot, WAN status, link rates (UPnP, no password) | yes | yes | partly | UPnP IGD SOAP; many routers turn UPnP off | done: `crates/lw-router/src/lib.rs`; causes `router_reboot`, `router_wan_down` |
| Router log (pasted text) | - | yes | yes | `analyze::parse_router_log` | done: cause `router_log` (FS A4) |
| Audit on demand: model, firmware, ports, CVE | yes | yes | yes | UPnP, HTTP title, SNMP, OpenWrt, MikroTik, TR-064 | done (frozen): `crates/lw-router/src/audit.rs`, `crates/lw-router/src/cve.rs` |
| Router busy with ICMP (rate limit) | yes | - | yes | internet answers while the gateway does not | done: FS A7, C2 |
| CPU, memory, temperature, conntrack, reboot reason, logs (periodic) | - | yes | partly | SNMP HOST-RESOURCES, OpenWrt ubus, MikroTik REST, SSH after an ADR | 0233 (peripheral) |
| AP-side client view | - | yes | partly | AP station table and logs for the monitor's MAC only | 0233 (peripheral) |
| Web-page scraping of router UIs | - | yes | no | fragile, vendor specific | not planned: ROADMAP §3 excludes it |

## 6. Access line

| Method | No router | With router | Possible | How | Status |
|---|---|---|---|---|---|
| Line fault inferred from probes | yes | - | yes | gateway fine, ISP hop or internet fails | done: `line_problem`, `upstream_problem` (ADR 0009) |
| DOCSIS levels, SNR, codewords, T3/T4 | - | yes | partly | SNMP DOCS-IF-MIB on the modem; often blocked | 0234 (peripheral); log text match done |
| DSL sync, SNR margin, CRC, resync | - | yes | partly | TR-064 `WANDSLInterfaceConfig`, SNMP line MIBs | 0234 (peripheral) |
| GPON optical power | - | yes | partly | ONT SNMP or JSON, where present | 0234 (peripheral) |
| LTE RSRP, RSRQ, SINR | - | yes | partly | MikroTik REST, OpenWrt ModemManager | 0234 (peripheral); LTE path: task 0127 |
| Public address change (WAN reconnect) | yes | yes | yes | STUN; UPnP `GetExternalIPAddress`; salted hash only | 0225 (core) |

## 7. ISP and internet

| Method | No router | With router | Possible | How | Status |
|---|---|---|---|---|---|
| Several internet targets | yes | - | yes | down only when all fail | done (FS C1) |
| ISP hop discovery, CGNAT hop | yes | - | yes | TTL walk 2-4 with `IP_RECVERR` | done: `crates/lw-sense/src/probe/mod.rs` |
| TCP connect | yes | - | yes | connect bound to the interface | done: `crates/lw-sense/src/probe/tcp.rs` |
| Latency and loss per hour and minute (no jitter: linkwatch has none) | yes | - | yes | RTT percentiles per hour and minute | done: `stages/iface_report.rs`, `pt_hour` |
| Per-hop trace on an incident (MTR-like) | yes | - | partly | TTL echoes, ≤ 36 packets per incident; ICMP rate limits | 0226 (core) |
| Path MTU and black hole | yes | - | yes | DF echoes with `IP_PMTUDISC_PROBE`; frag-needed from the error queue | probe built, level `deep` only, no rule reads it; each level and a finding: spec 0639 §6.4, not built |
| CGNAT and double NAT | yes | yes | yes | WAN address class, STUN against UPnP | 0225 (core) |
| IPv6 dual stack | yes | - | partly | ICMPv6 ping sockets, AAAA, TCP over IPv6 | 0228 (core) |
| Download speed and bufferbloat under download | yes | - | yes | HTTP download; RTT during the test | done: `crates/lw-speed`, `f_bufferbloat` (FS A9) |
| Upload speed and bufferbloat under upload | yes | - | yes | HTTP POST to a configured endpoint | 0232 (peripheral) |
| Evening congestion | yes | - | yes | peak against off-peak RTT and speed | partly done (`f_evening_speed`, `pt_evening`); by segment 0227 (core) |
| External vantage points (RIPE Atlas and similar) | - | - | partly | needs an account, credits and sharing data with a third party | not planned: account and privacy |
| Reverse-path and asymmetric routing | - | - | no | needs a probe point outside the home | not planned: no outside point |

## 8. Services

| Method | No router | With router | Possible | How | Status |
|---|---|---|---|---|---|
| DNS reachability and answer code | yes | - | yes | hand-built UDP query | done: `crates/lw-sense/src/probe/dns.rs` (FS A6) |
| DNS per resolver class (router, provider, public) | yes | - | yes | round robin, same rate | done: `crates/lw-sense/src/probe/dns_set.rs`, causes `dns_router`, `dns_provider`, `dns_all` (0224) |
| DNS answer with private address, resolver mismatch | yes | - | yes | answer checks | done: `check_dns` in `crates/lw-security/src/lib.rs` |
| NXDOMAIN rewriting, DNS interception | yes | - | partly | reserved names; "which resolver" names | 0230 (peripheral) |
| HTTP timing and captive portal | yes | - | yes | HTTP GET, TTFB, 204 check | 0231 (peripheral) |
| TLS handshake time | yes | - | yes | `lw-tls` behind a new feature | 0231 (peripheral) |
| DNS over HTTPS or TLS reachability | yes | - | yes | TLS stack | not planned: plain DNS gives the same reachability; TLS is not in the core build |
| VoIP quality (MOS) | yes | - | partly | a real call needs RTP and a far end; an E-model estimate (ITU-T G.107) adds no new data | not planned: no real calls; a derived display may come later |
| Traffic shaping or DPI detection | - | - | no | needs a controlled server pair and replayed traffic; false results are common | not planned: not reliable |
| Streaming or game-server tests | yes | - | partly | per-service servers, terms of use | not planned: generic probes cover reachability |

## 9. Analysis methods

| Method | Possible | How | Status |
|---|---|---|---|
| Layer verdict (where it broke) | yes | per-tick path states over all paths | done: `crates/lw-core/src/classify/`, `verdict/` |
| Attribution (whether the network is to blame) | yes | suspects, counter-evidence, causes | done: `crates/lw-core/src/analyze/attribution/` |
| Masking (inconclusive results, session blinds) | yes | per incident and per session | done: `attribution/blinding.rs`, `stages/masking.rs`, M15 in `compare/trust.rs` (M1-M16 except M7, M12) |
| Load incidents (fault under own load) | yes | speed test and own traffic | done (FS A9, B8) |
| Hour and evening patterns of drops | yes | episodes by local hour | done: `analyze/detect.rs` (`pt_hour`, `pt_evening`) |
| Evening congestion by segment | yes | quiet against evening RTT for gateway, ISP hop, internet | 0227 (core) |
| Compare sessions (rooms, devices) | yes | fingerprint, time alignment | done: `crates/lw-core/src/compare.rs` (FS A18) |
| Observer Trust in compare and advice (M15) | yes | trust level of each observer | done in compare and support pack: `crates/lw-core/src/compare/trust.rs` (`is_polluted`), `pack_rules/layers.rs` (`counted_sessions`); advice side not built |
| Labelled nights (confusion table) | yes | external labels for real fixtures | open in ARCHITECTURE §4.3; not part of this plan |
| Machine-learning anomaly models | yes | - | not planned: rules stay deterministic and explained (IA §8) |

## 10. Task order

Core first (p2), in id order; each task lists its scenarios, tests and files:

1. 0219 power source and VPN state (s) · 2. 0220 scan listener and soft driver reset (m) ·
3. 0221 Ethernet PHY telemetry (m) · 4. 0222 Observer Trust in compare and advice (s) ·
5. 0223 Wi-Fi station details (m) · 6. 0224 DNS per resolver class (m) ·
7. 0225 public address change and CGNAT (s) · 8. 0226 per-hop trace and PMTU (l) ·
9. 0227 evening congestion by segment (s, after 0129) · 10. 0228 IPv6 (l, after 0224 and 0226).

Peripheral (p3, after release 0.14.0, task 0133): 0229 cable test (after 0221), 0230 LAN health
(after 0224), 0231 HTTP and captive portal, 0232 upload, 0233 router telemetry, 0234 access line
(after 0233).
