# The most from each platform (spec for task 0640)

Status: accepted, 2026-12-22: the owner asked for all data of each platform; the coordinator reads that as D1 to D4 option a. D5 (a Windows computer): none now (section 11). Task: [tasks/0640](../../tasks/0640-spec-the-most-from-each-platform.md).
It extends [platform-signals.md](platform-signals.md): that document says what happens when a signal is missing, this one
says which sources each platform has. Code citations are for master `112f9320`.
State of 2026-12-26: L1 (0649), L2 (0650) and L4 (0685) are built. L3 is 0651; L5 and L6 are 0686.
Proved and refuted facts, first versions and rights (2026-12-23): [platform-facts.md](platform-facts.md). If a fact differs, that file is correct.
Dropped task ids in this file: 0407 is now 0678 and 0679; 0408 is now 0680 and 0681; 0653 is now 0685 and 0686.

## 1. Result in short

1. **Linux:** the best unread source costs almost nothing. The kernel sends "no beacon" and "no acknowledgement" notices to a
   netlink group that linkwatch already joins (L1). Two more sources separate this device from the network: the transmit
   watchdog of the adapter (L2) and the queues of this host (L3).
2. **macOS:** a normal program gets signal, noise, rate, channel, link, host state and the ISP hop. All of these ran.
   It does not get power save, channel load, retries, beacon loss or a disconnect reason. No public source was found.
3. **macOS 27 hides the MAC address of the router.** A normal program gets a fixed placeholder (seen with one router; the kernel source writes a
   constant). `compare` treats equal
   router MACs as "same network". So a simple port would call two different homes the same network. Section 6, trap 1.
4. **Windows:** one Wi-Fi query gives signal, rate and channel without the location permission (W2). Retry counters are declared,
   but a driver can leave them at 0 (W7). No Windows machine exists here, so nothing ran.
5. Neither macOS nor Windows has a proved source for `driver_reset`. Tests MT1 and WT3 answer it. Until then rule M18 stays.
6. Values of two platforms can share a name and a unit and still differ in meaning. Section 6 lists the pairs that
   `compare` must not compare.

## 2. How to read the tables

Each platform has one list of sources in two tables, because one table is too wide. The number (`L1`) joins them.
The rows are in order of value. The second table answers four questions for each recommended source:

- **a) Calibration:** what a calibration must test. Task 0639 designs the calibration.
- **b) Second device:** what a device on another platform adds, and if the values can be compared.
- **c) Path:** cable, Wi-Fi or both.
- **d) Change:** what happens when the adapter, the driver or the place changes.

| Word | Meaning |
|---|---|
| **ran** | A small read-only program ran on the development Mac (macOS 27.2.1, arm64, normal user, from a shell, 2026-12-22). |
| **documentation only** | A primary page or the source code of the system says it. Nobody ran it. |
| **not checked** | No source, or a source that does not answer the question. |

Rules for each row:

- No source starts a subprocess.
- A source that is absent, refused or filled with 0 by the driver is **missing**, never "good"
  ([ADR 0024](../adr/0024-the-session-stores-the-signals-its-platform-gives.md), `platform-signals.md` section 3).
- "Missing" uses the reasons that exist: `platform`, `not_built`, `permission`, `no_device`, `other`.
- Load numbers are from the Mac. The load on a Raspberry Pi was not measured.

"This device" means the measuring host: adapter, driver or system. It is the observer in the code.

## 3. Linux

Linkwatch already reads the station and survey data, the `mlme` and `scan` groups, link and address events, uevents, rfkill,
power state, PCIe error counters, `softnet_stat` drops, pressure (PSI), the kernel log facts and the interface error counters.
Task 0639 owns the kernel time stamps, `TCP_INFO` and the path MTU. [ethernet-telemetry.md](ethernet-telemetry.md) owns link modes,
EEE, CRC and the cable test. This section does not repeat them.

### 3.1 Sources that we do not read

Status of each row when this spec was written: **documentation only** (kernel source). Nobody had run them. L1, L2 and L4 are read now.

| # | Source | Question and conclusion | Rights, minimum | Load, privacy |
|---|---|---|---|---|
| L1 | `NL80211_CMD_NOTIFY_CQM` in the `mlme` group [[k1]][[k2]][[k3]] | Did the radio link fail, and when? `BEACON_LOSS_EVENT`: the access point was not heard. `PKT_LOSS_EVENT`: N frames in a row got no acknowledgement. Conclusion: the fault is between the adapter and the access point, not the line. It does not say which of the two. | none; present in 5.7, our minimum | events only; no address needs to be stored |
| L2 | `/sys/class/net/<if>/queues/tx-*/tx_timeout` [[k4]] | Did the adapter stop sending? Conclusion: this device (adapter or driver). It is evidence for `driver_reset`, not a proof alone: pause frames of a switch can possibly stop a queue too (not tested). | none; 3.3 | 1 small file per queue; no private data |
| L3 | Queue counters: `RTM_GETQDISC` [[k5]][[k6]] and `NL80211_ATTR_TXQ_STATS` of the radio [[k1]][[k7]] | Did packets wait or drop in this host? Conclusion: delay or loss before the packet left this device (own load). It clears the network for that part. | none for a read; 5.7 has both | 2 requests; proposal: each 10 s and at an incident; counters only |
| L4 | `ACK_SIGNAL_AVG`, `BEACON_SIGNAL_AVG` in the station data [[k1]] | Is only one direction weak? The acknowledgement comes after our frame; the beacon does not depend on our traffic. Conclusion: a weak radio place, with a second value beside `signal`. | none; 5.7 has both | no new request: the reply already has them; no private data |
| L5 | USB: `over_current_count` of the hub port, `power/control` of the adapter [[k8]][[k9]] | Did a USB adapter lose power, or may it sleep? Conclusion: this device. | none for a read; 2018 for the counter | 2 files each 60 s; do not store the serial number |
| L6 | Pause frames: ethtool `PAUSE_GET` with statistics [[k10]] | Did the switch or the router ask this host to stop, or the reverse? Conclusion: a full port on the cable, not the line. | none expected for a read, **not checked**; 5.10 | 1 request each 60 s; counters only |

Traps:

- **L1:** `SET_CQM` sets a signal threshold. It needs administrator rights and changes the adapter for all programs. We never use it.
  The station data has a beacon loss count already. The event adds the exact second and the lost acknowledgements.
  No event on a driver without support is "missing", not "no loss".
- **L2:** 0 has a meaning only if the driver has a transmit watchdog. A driver without one always gives 0.
- **L3:** the per-interface part of the Wi-Fi queue data covers only group traffic. Use the data of the whole radio.
  Several interfaces on one radio share it. A `noqueue` interface has no queue: missing, not 0.
- **L4:** the attribute is absent when the driver does not report it. Absent is missing.
- **L5:** `urbnum` counts requests, not errors. The files in [[k8]] have no general USB error counter.
- **L6:** absent attribute is missing. A bridge or a virtual interface has none.

### 3.2 The four questions

| # | a) Calibration must test | b) Second device | c) Path | d) Change of adapter, driver, place |
|---|---|---|---|---|
| L1 | Does this driver send each event at all? A quiet day must give a base rate. A real loss of the access point must give the event in the second of the failure. | A Mac or Windows host has no such event. It adds only "I lost the link too", which points to the access point. **Not comparable** as a number. Linux to Linux: the event, not the rate. | Wi-Fi | New adapter or driver: "does it send" is unknown again. New place: the base rate is not valid. |
| L2 | Does the driver have a watchdog, and is the counter readable? A forced hang is not safe, so the test is "present", not "works". | Windows and macOS have no equal counter. The other device shows that the network worked. **Not comparable.** | both, by driver | The counter starts at 0 with a new interface. A lower value is a restart, not a repair. |
| L3 | An upload of our own must raise the queue. An idle host must show about 0. | The other device sees delay from the shared line, not from this queue. If only one is slow and its queue is full, it is this device. **Not comparable** (bytes or packets of one host). | both | A new queue type or driver changes the size. Keep the type with the value. New place: no effect. |
| L4 | Is the value present and not constant? Does it move with `signal` when the device moves? | A Mac or Windows host has only one signal value. **Not comparable.** | Wi-Fi | New adapter: new base. New place: the change is the result that we want. |
| L5 | Is the adapter on USB? Is the counter readable for its port? | Nothing. It is a fact of one host. **Not comparable.** | both, USB only | Another port has another counter. Start again. |
| L6 | Does the driver give the statistics? Normal traffic must give a base. | Another device on the same switch can show if the port or the whole switch is full. **Not comparable** without the same switch and the same speed. | cable | New adapter, port or switch: start again. |

### 3.3 What common devices can give

"Yes" means that the driver source fills the value. "No" means that the reader must report "missing". All rows: documentation only.

| Device and Wi-Fi driver | L1 beacon loss | L1 lost acknowledgements | L4 | Already read, but absent here |
|---|---|---|---|---|
| Raspberry Pi, `brcmfmac` [[d1]] | no | no | no | retries, beacon loss; survey only with one firmware function |
| PC or laptop, Intel `iwlwifi` (mvm) [[d2]] | yes, `mac80211` | possible; test LT1 | beacon: yes | none found |
| PC or laptop, MediaTek `mt76` (mt7921 family) [[d3]] | yes, `mac80211` | possible; test LT1 | acknowledgement: yes | none found |
| PC or laptop, Realtek `rtw88` [[d4]] | yes, `mac80211` | possible; test LT1 | not checked | survey (channel load, noise) |
| PC or laptop, Realtek `rtw89` [[d6]] | yes, `mac80211` | possible; test LT1 | not checked | channel load; the survey has noise only |
| Older laptop, Qualcomm `ath10k` [[d5]] | yes, `mac80211` | no: the driver uses its own report | acknowledgement: declared, not checked | none found |

| Device and Ethernet driver | L2 watchdog | L6 pause statistics |
|---|---|---|
| Raspberry Pi 4, `genet` [[e1]] | yes | no |
| Raspberry Pi 5, `macb` [[e2]] | newer kernels only: not in 5.7 and 6.12 (review 0650) | yes |
| USB adapter, `r8152` [[e3]] | yes | no |
| PC, Realtek `r8169` [[e4]] | yes | only the RTL8125 family |
| PC or laptop, Intel `e1000e` [[e6]], `igc` [[e5]] | yes | not checked |
| Virtual interface (bridge, `veth`, tunnel) | not a measured path | not a measured path |

So **a Raspberry Pi gains L2 and L3 on both paths, L5 with a USB adapter, and L6 on a Pi 5.** Its built-in Wi-Fi gains nothing from L1 and L4.
A PC or laptop with a `mac80211` driver gains L1 to L4.

### 3.4 Best plan

1. Read first: L1, L2, L3. Then L4 (two more fields of a reply that we have). L5 and L6 last.
2. Root or administrator rights: none of L1 to L6 needs them by the source that we read.
3. Stays impossible for a normal service: which program loads the CPU of the access point, the radio of the router, and the
   state inside the adapter firmware. Only the router log or a monitor-mode adapter helps (task 0559 is dropped).

## 4. macOS

### 4.1 Sources

| # | Source | Question and conclusion | Rights, minimum | Load, privacy | Status |
|---|---|---|---|---|---|
| M1 | Link: `SIOCGIFMEDIA` [[a1]], interface counters `IFDATA_GENERAL` (not `NET_RT_IFLIST2`: [platform-facts.md](platform-facts.md) MF10), kernel event socket (link on, off, detached) | Is there a link? Conclusion: "no link" (cable, access point or adapter) or a fault behind the link. | none; minimum not checked | 0.9 µs and 73 µs of CPU per read; events are pushed; no private data if addresses are dropped | **ran** (state, counters, socket). A link event was not seen. |
| M2 | ICMP datagram socket with a TTL, `IP_BOUND_IF` for the path | Router, ISP hop or internet? Conclusion: the layer. | none from a shell; local network rule below | same as on Linux; the hop address is private | **ran**: TTL 1, 2 and 3 gave "time exceeded" |
| M3 | Clocks: `CLOCK_MONOTONIC` minus `CLOCK_UPTIME_RAW`; `kern.sleeptime`, `kern.waketime`; `IORegisterForSystemPower` [[a2]] | Did this device sleep? Conclusion: this device, not the network. | none; minimum not checked | 2 clock reads; no private data | **ran**: past sleep is visible. A sleep in a run: MT2 |
| M4 | CoreWLAN: signal, noise, rate, channel, PHY mode; event "link quality changed" [[a3]][[a4]] | Is the radio place weak or noisy? Conclusion: Wi-Fi layer. | no location permission for these values; 10.10 for events | 11.6 ms per read of signal and noise; event about each 2 s; no private data | **ran**: values present, 44 link quality events in 90 s |
| M5 | Host: `thermalState` [[a5]], memory pressure source [[a6]], `host_statistics64`, power source | Was this device slow? Conclusion: this device. | none; 10.10.3 and 10.9 | small; no private data | **ran**: heat and CPU present; the memory source registers, no notice seen (MT9) |
| M6 | SystemConfiguration: primary interface, router, DNS servers, DHCP lease [[a7]] | Did the address, the route or the DNS change? Conclusion: DHCP, DNS or a VPN route. | none; minimum not checked | events are pushed; addresses are private: store as on Linux | **ran** (read); a change was not seen |
| M7 | Network.framework path: status, reason, link quality [[a8]] | Does the system itself say that the path is bad, and why (no Wi-Fi permission, no local network permission, VPN off)? Conclusion: this device's settings, or a second opinion. | none; 10.14, reason 11, link quality 26 | pushed; no private data | **ran**: status and quality present |
| M8 | IOKit notices: "service terminated" and driver interest [[a2]] | Did the adapter go away? Conclusion: this device (`driver_reset`). | none; minimum not checked | pushed; no serial number stored | registration **ran**; whether a reset sends it: **not checked**, MT1 |
| M9 | `TCP_CONNECTION_INFO` on our own socket | Equivalent of `TCP_INFO`: kernel RTT, retransmitted bytes. Conclusion: host delay or path delay. | none; minimum not checked | 1 call; own connection only | **ran**: RTT and segment size present; retransmission counters were 0 on a new connection |
| M10 | `ntp_adjtime`, a read without change | Is the clock correct? Conclusion: may `compare` join this host by time? | none; minimum not checked | 1 call; no private data | **ran** on a good clock. The answer on a bad clock: **not checked**, MT3 |

Other equivalents of task 0639:

- **Receive time stamp:** `SO_TIMESTAMP_MONOTONIC` on the ICMP socket **ran**: the message arrives. A send stamp was not found, so only
  one half of the host delay is visible.
- **Path MTU:** "do not fragment" works on the ICMP socket (**ran**). A packet above the MTU of the interface gives an error at once.
  An error message from a router on the path: **not checked**.

### 4.2 Traps that the runs found

1. **The router MAC is a placeholder.** The table of neighbours is empty for a normal program. A question for the one route
   gives `02:00:00:00:00:00`. This ran with one router. The kernel source writes this constant [[a15]] for a process without
   an entitlement [[a9]][[a10]]. See section 6, trap 1.
   When this started, and what macOS 14 to 26 do: **not checked** (MT7).
2. **`IFF_RUNNING` is 1 on a port with no cable.** `SIOCGIFMEDIA` correctly says "not active". Use only the second one for `carrier`.
3. **System-wide TCP statistics read well and are all 0.** The system setting `net.inet.tcp.disable_access_to_stats` was 1.
   [[a11]] So "0 retransmissions" would be false good news. Do not use them.
4. **The Ethernet error dictionary in IOKit exists also for Wi-Fi, all 0.** Existence does not prove that a driver fills it.
   The CRC and alignment errors of a real cable: **not checked** (MT6). Until then they are missing.
5. **The link speed in IOKit is 0** on Wi-Fi and on a USB network adapter. 0 is missing. `SIOCGIFMEDIA` gives the media type.
6. **SSID, BSSID and country are empty** without the location permission. Cached scan results have signal and channel, but no
   channel load element.
7. `thermalState` said "fair" while the older pressure level said "heavy". Use one of them, always the same one: `thermalState`.

### 4.3 The four questions

| # | a) Calibration must test | b) Second device | c) Path | d) Change of adapter, driver, place |
|---|---|---|---|---|
| M1 | A cable out and in, and Wi-Fi off and on, must give "no link" in the same second. Are the error counters more than 0 on a bad cable? | Confirms a power cut of the router: both lose the link. **State: comparable.** Error counters: not comparable (trap 10). | both | A USB or Thunderbolt adapter gets a new index and name: a new path, counters from 0. |
| M2 | The host delay of the probe, and if the ISP hop answers. | Best use of two devices: the same target in the same second. **Comparable**: ms, same meaning, 1 s step. Windows ICMP is not (trap 7). | both | New adapter: new host delay. New place: new ISP hop, new network. |
| M3 | One sleep and wake: the length must agree with the wall clock. | The other device proves that the network stayed up in that time. **Length: comparable** (seconds). | both | No effect of adapter or place. A system update needs one new test. |
| M4 | Is the value constant (a driver that does not update)? The spread at a fixed place. | Same room, two devices: do both become weak? **Compare the direction of a change, not the level** (traps 3 and 4). Step: 1 s read, about 2 s update. | Wi-Fi | New adapter or place: new base for signal, noise and rate. Channel keeps its meaning. |
| M5 | Load the CPU: does the probe delay grow when `thermalState` grows (MT8)? | Shows that a slow host is one host only. **Not comparable** (trap 8). | both | No effect of the place. A new Mac needs a new test. |
| M6 | A renewed lease and a changed DNS server must give an event. | Same DNS and same subnet support "same network". **Comparable** as text, after the privacy rule. | both | New place: new values. This is the sign of a new network. |
| M7 | Does the quality fall when M2 and M4 fall? | Windows and Linux have no equal value. **Not comparable.** | both | A system update can change the scale. |
| M8 | MT1. Without it the source has no value. | The other device stayed up: this supports "this device". **State only.** | both | A pulled USB adapter gives the same notice as a reset. The time until it returns separates them. |
| M9 | The difference between our time and the kernel time on an idle and a busy host. | **Comparable with Linux** after a change of the unit (trap 6). | both | As M2. |
| M10 | MT3. | Without a correct clock on both hosts, no join by the second. **Comparable: yes or no only** (trap 9). | both | No effect. |

### 4.4 Permissions: which kind of program

| Kind | Gets | Does not get |
|---|---|---|
| **LaunchDaemon, no signature needed for these sources** (recommended base) | Local network access is automatic for a daemon [[a12]]. By the runs from a shell: M1 to M10. **From `launchd`: not checked (MT5).** | SSID, BSSID, country, router MAC |
| Signed agent of the logged-in user | It can ask for the location permission [[a13]], so SSID and BSSID are possible | Works only after login. Local network access is **not** automatic for an agent [[a12]]. A developer reported an empty SSID with the permission given (forum, second-hand). |
| Restricted entitlement for the router MAC | The real MAC. Apple must approve it. The name `com.apple.developer.networking.topology-observation` is **second-hand** (forum and public projects); no Apple page was found. | Not possible for a program that each user builds. |

### 4.5 Best plan for task 0407

1. **First, before each other reader:** a router MAC that is the placeholder, all zero or empty is `missing: permission`. Never store it.
2. Then M1, M2 and M3. They give the path state, the layer and the sleep. Then M4, M5 and M6.
3. Then M9 and M10. M7 is a second opinion and can wait.
4. Run MT1 early. It decides if a Mac session can ever be "healthy" (`platform-signals.md` section 1).
5. Administrator rights: only to install the daemon. A signed app: only for the network name.
6. **Stays impossible** with public sources: power save, channel load, retries, beacon loss, disconnect reason, temperature in degrees. The
   first signal set should say `platform` for `power_save`, `wifi_busy`, `wifi_retries`, `wifi_beacon_loss`, `wifi_disconnect` and `temperature`.
   `gateway_mac` and `wifi_id` are `permission`.

## 5. Windows

No machine exists. Each row is **documentation only**, unless it says **not checked**.

### 5.1 Sources

| # | Source | Question and conclusion | Rights, minimum | Load, privacy |
|---|---|---|---|---|
| W1 | `GetIfEntry2` [[w1]], `NotifyIpInterfaceChange` [[w2]], `NotifyRouteChange2` [[w3]] | Is there a link, at which speed, with errors? Did the route change (VPN)? Conclusion: "no link", or a fault behind it. | none stated; Vista | read each 1 s, events are pushed; drop the MAC and the adapter name |
| W2 | `WlanQueryInterface` with `realtime_connection_quality` [[w4]][[w5]][[w6]] | Is the radio place weak? Conclusion: Wi-Fi layer. It gives signal, rates, channel centre and width for each link. | **no location permission** by the page; minimum: **not checked** | read each 1 s; no private data |
| W3 | `IcmpSendEcho2Ex` with a TTL [[w7]][[w8]] | Router, ISP hop or internet? Conclusion: the layer. | none stated; Vista SP1 or later, see the page | as on Linux; the hop address is private |
| W4 | `SIO_TCP_INFO` on our own socket [[w9]][[w10]] | Kernel RTT in µs, repeated bytes, repeated SYN. Conclusion: delay and loss with a finer step than W3. | none stated; Windows 10 1703 | 1 call; own connection only |
| W5 | `QueryInterruptTime` [[w11]] minus `QueryUnbiasedInterruptTime` [[w12]]; suspend notice [[w13]] | Did this device sleep? Conclusion: this device. | none stated; Windows 10, 7 and 8 | 2 clock reads; no private data |
| W6 | WLAN notices of the source ACM: connected, disconnected, scan complete, power setting changed [[w14]][[w15]] | Did another program scan? Was Wi-Fi power save switched? Conclusion: this device. A disconnect gives the time, **not the reason** [[w16]]. | none stated for ACM; XP SP3 to 8 by notice | pushed; the data has the SSID: drop it |
| W7 | `WlanQueryInterface` with `statistics` [[w4]][[w17]] | Do frames need repeats or fail? Conclusion: Wi-Fi layer. | not in the location list [[w6]]; Vista | read each 1 s; no private data. **A driver can give 0.** |
| W8 | Host: `GetSystemTimes` [[w18]], low memory notice [[w19]], `MhzLimit` [[w20]][[w21]], `GetSystemPowerStatus` [[w22]] | Was this device slow or hot? Conclusion: this device. | none stated; XP | each 1 to 10 s; no private data |
| W9 | `CM_Register_Notification` for network adapters [[w23]] | Did the adapter go away? Conclusion: this device (`driver_reset`). | none stated; Windows 8 | pushed; the device path has a serial number: drop it |
| W10 | `GetAdaptersAddresses` [[w24]], `GetIpNetTable2` [[w25]], `GetBestRoute2` [[w26]] | Address, lease, DNS, router MAC, route of a VPN. Conclusion: DHCP, DNS, route, and "same network" in `compare`. | none stated; Vista | at events and each 60 s; private: store as on Linux |

Equivalents of task 0639: packet time stamps exist for UDP sockets and need support of the adapter and a setting [[w27]], so not for
ICMP. Path MTU: `IP_MTU` and `IP_USER_MTU` on our own socket [[w28]].

Needs more rights, so not in the base:

- The **reason** of a disconnect ([[w29]], a reason code) comes only with the source MSM. The page asks for the `wiFiControl` capability [[w6]][[w30]].
- **ETW** sessions need an administrator, the group "Performance Log Users" or a system service account [[w31]].
- **TCP extended statistics** need an administrator [[w32]]. W4 gives the important part without it.
- SSID, BSSID and the list of access points need the location permission since Windows 11 24H2 [[w6]].

### 5.2 The four questions

| # | a) Calibration must test | b) Second device | c) Path | d) Change of adapter, driver, place |
|---|---|---|---|---|
| W1 | Cable out and in must give an event. Do the error counters move on a bad cable? | Both lose the link: router or its power. **State: comparable.** Counters: not (trap 10). | both | A new adapter has a new identifier: a new path, counters from 0. |
| W2 | Is it constant? The spread at a fixed place. Is the channel number plausible (trap 5)? | As M4: **the direction, not the level.** Use `lRssi`, never `ulLinkQuality` (trap 3). | Wi-Fi | New adapter, driver or place: new base. |
| W3 | How often is the router RTT 0 or 1 ms? | Loss and layer: **comparable.** RTT: **not** for the router, whole ms only (trap 7). | both | New place: new ISP hop. |
| W4 | Kernel time against our own time on an idle and a busy host. | **Comparable with Linux** (both µs) and with macOS after a unit change (trap 6). | both | New adapter: new host delay. |
| W5 | One normal sleep and one "modern standby" (WT6). | The other device proves that the network stayed up. **Length: comparable.** | both | No effect of the adapter or place. |
| W6 | A scan from the Wi-Fi menu must give the notice (WT4). Which part of the notices comes to a service (WT1)? | A scan of one device does not explain a failure of two. **Event time only.** | Wi-Fi | Some adapters scan without a notice: test again with a new driver. |
| W7 | The counters must grow under load. All 0 after 1000 frames means missing. | **Not comparable with Linux** (trap 2). Same device over time: yes. | Wi-Fi | New driver: "does it fill" is unknown again. A smaller value is a restart. |
| W8 | Load the CPU: does the probe delay grow when `MhzLimit` falls (WT8)? | Not comparable (trap 8). CPU share: comparable in %. | both | No effect of the place. |
| W9 | Disable and enable the adapter, and one driver reset (WT3). | The other device stayed up: supports "this device". **State only.** | both | A pulled USB adapter gives the same notice as a reset. |
| W10 | Lease, DNS and route must change at a new network. | Router MAC: **comparable with Linux.** Never with a macOS placeholder. | both | New place: new values. This is the sign of a new network. |

### 5.3 Best plan for task 0408

1. First: W1, W3, W5. They give path state, layer and sleep. Add W4 at once, because W3 has a step of 1 ms.
2. Then W2, W6, W8, W10. Then W9 and W7, both only after their tests.
3. A normal service, no location, no administrator in operation. A signed app or a capability only for the network name and the reason code.
4. **Stays impossible or not found:** channel load, noise and beacon loss (no field in the pages that we read); a clear clock state (only a
   remote protocol of the time service was found); temperature in degrees. The first signal set says `platform` for them.

## 6. Traps for `compare`: same name, other meaning

"Rule" is what `compare` must do. The Linux meaning is from [[k1]] and the present readers.

| # | Name | Linux | macOS | Windows | Rule |
|---|---|---|---|---|---|
| 1 | router MAC | real | placeholder `02:00:00:00:00:00` (**ran**, one router; a constant in the source) | real (W10) | The placeholder is missing. It is never `same` and never `different`. Task 0648 (built) does this: a placeholder is read as missing (`crates/lw-core/src/target_network.rs`). |
| 2 | retries | number of repeats (`tx retries`) | none | number of **frames** that needed one or more repeats [[w17]] | Do not compare. 1 frame with 5 repeats is 5 on Linux and 1 on Windows. |
| 3 | signal quality | dBm of the last or of the average frame | dBm; path quality is another scale (M7) | dBm (`lRssi`), and 0 to 100 % that is -100 to -50 dBm [[w5]] | Compare only dBm, and only the change on each device. |
| 4 | noise | dBm of the survey, by driver | dBm, method not documented | no field found | Do not compare. Use it for one device over time. |
| 5 | channel | main 20 MHz channel, MHz | channel number | **centre** of the channel; the field is named `Mhz` and its text says kHz [[w33]] | Compare the band. Compare the channel only after a change to one form. |
| 6 | TCP RTT and retransmission | µs; segments | **ms** (SDK header); bytes and packets | µs; bytes [[w10]] | Change RTT to one unit. Compare bytes with bytes only. |
| 7 | ICMP RTT | our clock, steps below 1 ms | as Linux | whole ms [[w8]] | Below 10 ms do not compare Windows with another platform. (10 ms is an estimate: 1 ms is then 10 %.) |
| 8 | throttled | the CPU was slowed, a counter | four heat levels of the system | a frequency limit in MHz | Compare "yes, no, missing" only. |
| 9 | clock is correct | state of the kernel clock | same call; the truth is not proved (MT3) | none | Missing on one side gives the clock warning. |
| 10 | errors and drops | by driver; drops can include unknown protocols | total errors; drops of the input queue apart | errors and discards are apart; a discard is not an error [[w1]] | Do not compare numbers. "More than 0 and grows" is a finding of one host. |
| 11 | "running" or "up" | carrier is present | `IFF_RUNNING` is 1 without a cable (**ran**) | `OperStatus` and media state | Compare only our own `carrier`, made from the correct source. |
| 12 | monotonic clock | stops in sleep | **continues** in sleep | two calls, one of each kind | Never store the raw clock for a comparison. Store the length of the sleep. |
| 13 | disconnect reason | reason code of 802.11 | none | own Windows reason codes | Map to "access point ended it", "this device ended it", "not known" first. |
| 14 | link rate | last frame to the access point | transmit rate, Mbps | rate of the association, unit not stated for W2 | Do not compare until WT1 gives the unit. |

## 7. Sources that we drop

| Source | Reason |
|---|---|
| Linux: eBPF, tracepoints, `drop_monitor` [[k11]] | Needs strong capabilities. It would see traffic of other programs. L2 and L3 answer the same question. |
| Linux: `sock_diag` of other programs, `debugfs`, `ethtool -S` strings | Private data; root only; names differ for each driver. |
| Linux: airtime of the station, regulatory events | Only a few drivers, or a rare event without a conclusion. |
| macOS: unified log (`OSLogStore`) [[a14]] | **Ran:** 60 s of Wi-Fi entries took 16.4 s to read. It needs an administrator account. The text is not a stable interface. |
| macOS: undocumented store keys (router MAC, channel load of the Wi-Fi driver), private frameworks | They exist, but Apple can remove them. The router MAC key would go around a privacy control. Not a base. |
| Windows: ETW, TCP extended statistics, performance counters | More rights, or the same value as W1 and W4. Possible later as an extra for one question. |

## 8. Hard cases

| Case | Behaviour |
|---|---|
| The API exists and the driver gives 0 | Missing until the value was more than 0 once on this adapter and driver. Applies to W7, M9 retransmissions, Ethernet errors on macOS, and L2 without a watchdog. |
| A private or undocumented API | Named in section 7. Never the base. |
| A signed app, entitlement, location or administrator | Sections 4.4 and 5.1. The base works without them, and the value is `missing: permission`. |
| A background service has less than the shell | Not proved on both platforms. MT5 and WT1 come before the first release of an observer. |
| Another version of the system | The minimum is in the table. Below it: `missing: platform`. If a call fails although the version is right: `missing: other`. |
| A virtual or USB adapter | A virtual interface is not a measured path. A USB adapter can have speed 0, no error counters and a new index after each plug. |
| The permission changes in a session | The `Signals` event of `platform-signals.md` section 3.2. |
| Two devices, one platform limited | `compare` uses only values that section 6 allows. The limited device never makes the other one worse. |

## 9. Named tests

Each test has one yes-or-no question. A test on the Mac that changes a setting needs the consent of the owner.

| Test | Do | Question |
|---|---|---|
| MT1 | Wi-Fi off and on; a USB adapter out and in; a driver restart if one occurs | Which of index change, "detached" event and IOKit "terminated" comes at a reset? |
| MT2 | Sleep for 2 minutes in a run | Do the clocks and the power notice agree within 1 s? |
| MT3 | A Mac with automatic time off and a wrong clock | Does `ntp_adjtime` say "not synchronized"? |
| MT4 | Open the Wi-Fi menu | Does "scan cache updated" come at a scan of another program? (In 90 passive seconds: 0 events.) |
| MT5 | The same programs as a LaunchDaemon, no user logged in | Does each of M1 to M10 give the same presence? |
| MT6 | A built-in and a USB Ethernet port, a good and a bad cable | Are speed and error counters filled? |
| MT7 | macOS 14, 15 and 26 | Is the router MAC real or the placeholder? |
| MT8 | CPU load until `thermalState` changes | Does the probe delay grow with it? |
| MT9 | Fill the memory on a test Mac | Does the memory source give a notice before the probes become late? |
| WT1 | W1 to W10 as a service, no location; Windows 10 22H2 and Windows 11 | Which are refused? Which version has W2? Which unit has its rate? |
| WT2 | W7 on Intel, MediaTek and Realtek under load | Do the counters grow? |
| WT3 | Disable and enable the adapter; one driver reset | Does W9 or the interface index show it? |
| WT4 | Scan from the Wi-Fi menu | Does "scan complete" come to our service? |
| WT5 | Start with power save on | Can the first value be read, not only a change? |
| WT6 | Sleep and modern standby | Does W5 show the correct length? |
| WT7 | Stop the time service, set a wrong clock | Does any local call show it without administrator rights? |
| WT8 | CPU load and heat | Does `MhzLimit` fall when the probes become late? |
| WT9 | A good and a bad cable | Do the errors of W1 grow? Does the event come in the same second? |
| LT1 | Access point off, and a weak place, with `iwlwifi`, `mt76`, `rtw88` | Does each L1 event come? |
| LT2 | Our own upload on a Raspberry Pi and a PC | Does L3 grow? What is the CPU load of the read? |

## 10. Small tasks in order of value

The coordinator gives the numbers. None has web UI work. Each new signal also needs a name, a row in `platform-signals.md` and a line for M18.

| # | Task | Size | Why at this place |
|---|---|---|---|
| 1 | `compare` and the reader: a placeholder, zero or empty router MAC is missing (trap 1). A test with two sessions. | s | A wrong "same network" is a false result. Works today with synthetic sessions. |
| 2 | Linux L1: read the two notices in the group that we join; store "supported: not known" until the first event | s | New proof of a radio fault, no load, no rights |
| 3 | Linux L2: the transmit watchdog, with the list of drivers that have one | s | Direct proof of "this device" |
| 4 | Run MT1 to MT5 on the development Mac, with consent | s | MT1 decides the health mark of each Mac session |
| 5 | Linux L3: queues at an incident and each 10 s; first LT2 for the load | m | Separates own load from the network |
| 6 | Task 0407, part 1: M1, M2, M3 and the signal set | m | The base of a Mac observer |
| 7 | Task 0407, part 2: M4, M5, M6 | m | Wi-Fi and host evidence |
| 8 | `compare`: the rules of section 6 for traps 2 to 14, in one table in the code | m | Needed before the first session of another platform is compared |
| 9 | Get a Windows machine; WT1 to WT4 with small programs | s | Without it task 0408 is a guess |
| 10 | Task 0408, part 1: W1, W3, W4, W5 and the signal set | m | The base of a Windows observer |
| 11 | Task 0408, part 2: W2, W6, W8, W10; W7 and W9 by test result | m | Wi-Fi and host evidence |
| 12 | Linux L4, then L5, then L6 | s each | Help only some devices |

## 11. Decisions for the owner

| # | Question | Options (recommended first) | Main reason |
|---|---|---|---|
| D1 | Which kind of program is the Mac observer? | **a) A LaunchDaemon without the location permission.** b) A signed agent of the user. | It measures without a login and has local network access. Cost: no network name. |
| D2 | Router MAC on a Mac | **a) Missing now; ask Apple for the entitlement later.** b) The undocumented key. | b) goes around a privacy control and can stop with each update. Cost of a): `compare` says at most `likely`. |
| D3 | Linux L1 to L3 before the Mac and Windows observers? | **a) Yes, tasks 1 to 3 first.** b) After them. | They are small, and they help each user of today. |
| D4 | Windows base | **a) No administrator, no ETW, no location in operation.** b) A service with full rights. | Less risk for the user. Cost: no reason of a disconnect. |
| D5 | A Windows machine for tests | **a) Get one with a common Wi-Fi adapter before 0408 starts.** b) Build from the documentation. | The documentation does not say which drivers fill the counters. A virtual machine usually has no Wi-Fi adapter. |

**Owner, 2026-12-22:** collect everything that each platform gives. The coordinator reads this as a) for D1 to D4. Tasks: 0649 to 0653 (Linux), 0678 and 0679 (macOS), 0680 and 0681 (Windows). D5: no Windows computer now, maybe later, so 0680 and 0681 wait. No test may switch Wi-Fi off or put the development Mac to sleep: it stops the agents. Such a test on a runner needs a yes of the owner each time.

**Recommendation:** accept a) for each. Start with task 1, because it prevents a false result, and with L1, because it costs least.

## 12. Not verified

- Nothing ran on Linux or Windows for this document. Linux rows come from the source of master (read 2026-12-22); a distribution
  kernel can differ.
- The Mac runs were from a shell on one Mac with one system version. No daemon, no cable, no sleep, no outage, no change of a setting.
- Some Mac sources have no web page: kernel event socket, `TCP_CONNECTION_INFO`, the clocks, the ICMP options. They come from the SDK headers of the development Mac.
- The minimum of several Mac and Windows sources, where the tables say so.
- Entitlement name and reports about agents come from forum excerpts. The pages could not be opened directly.
- Load on a Raspberry Pi. The read intervals (1, 10, 60 s) are proposals, no data.

## 13. Sources

Linux (`torvalds/linux`, master): [[k1]] nl80211 header, [[k2]] nl80211 events, [[k3]] beacon loss, [[k4]] queue files, [[k5]] qdisc, [[k6]] queue statistics,
[[k7]] radio queue statistics, [[k8]] USB files, [[k9]] USB power, [[k10]] ethtool netlink, [[k11]] drop monitor. `PKT_LOSS_EVENT` is sent in [[k12]].

[k1]: https://github.com/torvalds/linux/blob/master/include/uapi/linux/nl80211.h
[k2]: https://github.com/torvalds/linux/blob/master/net/wireless/nl80211.c
[k3]: https://github.com/torvalds/linux/blob/master/net/mac80211/mlme.c
[k4]: https://github.com/torvalds/linux/blob/master/Documentation/ABI/testing/sysfs-class-net-queues
[k5]: https://github.com/torvalds/linux/blob/master/net/sched/sch_api.c
[k6]: https://github.com/torvalds/linux/blob/master/net/core/gen_stats.c
[k7]: https://github.com/torvalds/linux/blob/master/net/mac80211/cfg.c
[k8]: https://github.com/torvalds/linux/blob/master/Documentation/ABI/testing/sysfs-bus-usb
[k9]: https://www.kernel.org/doc/html/latest/driver-api/usb/power-management.html
[k10]: https://docs.kernel.org/networking/ethtool-netlink.html
[k11]: https://github.com/torvalds/linux/blob/master/net/core/drop_monitor.c
[k12]: https://github.com/torvalds/linux/blob/master/net/mac80211/status.c
[d1]: https://github.com/torvalds/linux/blob/master/drivers/net/wireless/broadcom/brcm80211/brcmfmac/cfg80211.c
[d2]: https://github.com/torvalds/linux/blob/master/drivers/net/wireless/intel/iwlwifi/mvm/mac80211.c
[d3]: https://github.com/torvalds/linux/blob/master/drivers/net/wireless/mediatek/mt76/mt792x_core.c
[d4]: https://github.com/torvalds/linux/blob/master/drivers/net/wireless/realtek/rtw88/mac80211.c
[d5]: https://github.com/torvalds/linux/blob/master/drivers/net/wireless/ath/ath10k/mac.c
[d6]: https://github.com/torvalds/linux/blob/master/drivers/net/wireless/realtek/rtw89/mac80211.c
[e1]: https://github.com/torvalds/linux/blob/master/drivers/net/ethernet/broadcom/genet/bcmgenet.c
[e2]: https://github.com/torvalds/linux/blob/master/drivers/net/ethernet/cadence/macb_main.c
[e3]: https://github.com/torvalds/linux/blob/master/drivers/net/usb/r8152.c
[e4]: https://github.com/torvalds/linux/blob/master/drivers/net/ethernet/realtek/r8169_main.c
[e5]: https://github.com/torvalds/linux/blob/master/drivers/net/ethernet/intel/igc/igc_main.c
[e6]: https://github.com/torvalds/linux/blob/master/drivers/net/ethernet/intel/e1000e/netdev.c
[a1]: https://github.com/apple-oss-distributions/xnu/blob/main/bsd/net/if_media.h
[a2]: https://developer.apple.com/documentation/iokit/iokitlib_h
[a3]: https://developer.apple.com/documentation/corewlan/cwinterface
[a4]: https://developer.apple.com/documentation/corewlan/cweventtype/linkqualitydidchange
[a5]: https://developer.apple.com/documentation/foundation/processinfo/thermalstate-swift.property
[a6]: https://developer.apple.com/documentation/dispatch/dispatch_source_type_memorypressure
[a7]: https://developer.apple.com/documentation/systemconfiguration
[a8]: https://developer.apple.com/documentation/network/nwpath/linkquality-swift.property
[a9]: https://github.com/apple-oss-distributions/xnu/blob/main/bsd/net/rtsock.c
[a10]: https://github.com/apple-oss-distributions/xnu/blob/main/bsd/net/route.c
[a11]: https://github.com/apple-oss-distributions/xnu/blob/main/bsd/netinet/tcp_usrreq.c
[a12]: https://developer.apple.com/documentation/technotes/tn3179-understanding-local-network-privacy
[a13]: https://developer.apple.com/documentation/corelocation/requesting-authorization-to-use-location-services
[a14]: https://developer.apple.com/documentation/oslog/oslogstore
[a15]: https://github.com/apple-oss-distributions/xnu/blob/main/bsd/net/dlil.c
[w1]: https://learn.microsoft.com/en-us/windows/win32/api/netioapi/ns-netioapi-mib_if_row2
[w2]: https://learn.microsoft.com/en-us/windows/win32/api/netioapi/nf-netioapi-notifyipinterfacechange
[w3]: https://learn.microsoft.com/en-us/windows/win32/api/netioapi/nf-netioapi-notifyroutechange2
[w4]: https://learn.microsoft.com/en-us/windows/win32/api/wlanapi/ne-wlanapi-wlan_intf_opcode
[w5]: https://learn.microsoft.com/en-us/windows/win32/api/wlanapi/ns-wlanapi-wlan_realtime_connection_quality
[w6]: https://learn.microsoft.com/en-us/windows/win32/nativewifi/wi-fi-access-location-changes
[w7]: https://learn.microsoft.com/en-us/windows/win32/api/icmpapi/nf-icmpapi-icmpsendecho2ex
[w8]: https://learn.microsoft.com/en-us/windows/win32/api/ipexport/ns-ipexport-icmp_echo_reply
[w9]: https://learn.microsoft.com/en-us/windows/win32/winsock/sio-tcp-info
[w10]: https://learn.microsoft.com/en-us/windows/win32/api/mstcpip/ns-mstcpip-tcp_info_v0
[w11]: https://learn.microsoft.com/en-us/windows/win32/api/realtimeapiset/nf-realtimeapiset-queryinterrupttime
[w12]: https://learn.microsoft.com/en-us/windows/win32/api/realtimeapiset/nf-realtimeapiset-queryunbiasedinterrupttime
[w13]: https://learn.microsoft.com/en-us/windows/win32/api/powerbase/nf-powerbase-powerregistersuspendresumenotification
[w14]: https://learn.microsoft.com/en-us/windows/win32/api/wlanapi/ne-wlanapi-wlan_notification_acm-r1
[w15]: https://learn.microsoft.com/en-us/windows/win32/api/wlanapi/ne-wlanapi-wlan_power_setting-r1
[w16]: https://learn.microsoft.com/en-us/windows/win32/api/wlanapi/ns-wlanapi-wlan_connection_notification_data
[w17]: https://learn.microsoft.com/en-us/windows/win32/api/wlanapi/ns-wlanapi-wlan_phy_frame_statistics
[w18]: https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getsystemtimes
[w19]: https://learn.microsoft.com/en-us/windows/win32/api/memoryapi/nf-memoryapi-creatememoryresourcenotification
[w20]: https://learn.microsoft.com/en-us/windows/win32/api/powerbase/nf-powerbase-callntpowerinformation
[w21]: https://learn.microsoft.com/en-us/windows/win32/power/processor-power-information-str
[w22]: https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-getsystempowerstatus
[w23]: https://learn.microsoft.com/en-us/windows/win32/api/cfgmgr32/nf-cfgmgr32-cm_register_notification
[w24]: https://learn.microsoft.com/en-us/windows/win32/api/iphlpapi/nf-iphlpapi-getadaptersaddresses
[w25]: https://learn.microsoft.com/en-us/windows/win32/api/netioapi/nf-netioapi-getipnettable2
[w26]: https://learn.microsoft.com/en-us/windows/win32/api/netioapi/nf-netioapi-getbestroute2
[w27]: https://learn.microsoft.com/en-us/windows/win32/winsock/winsock-timestamping
[w28]: https://learn.microsoft.com/en-us/windows/win32/winsock/ipproto-ip-socket-options
[w29]: https://learn.microsoft.com/en-us/windows/win32/nativewifi/wlan-reason-code
[w30]: https://learn.microsoft.com/en-us/windows/win32/api/wlanapi/ne-wlanapi-wlan_notification_msm-r1
[w31]: https://learn.microsoft.com/en-us/windows/win32/api/evntrace/nf-evntrace-enabletraceex2
[w32]: https://learn.microsoft.com/en-us/windows/win32/api/iphlpapi/nf-iphlpapi-setpertcpconnectionestats
[w33]: https://learn.microsoft.com/en-us/windows/win32/api/wlanapi/ns-wlanapi-wlan_realtime_connection_quality_link_info
