# Inventory: each value that the network and the hardware can give (task 0676)

Status: in use, 2026-12-22. The coordinator took the defaults D1 b, D2 b, D3 a, D4 a, D5 a; the owner may change them. Docs only. Base: ec154fb5.
Scope (owner 2026-12-22): the network, and the hardware as far as it touches the connection. Other host values only when they can disturb a measurement.
The two earlier specifications start from a question: "which fault does this prove". This one starts from the interfaces of the kernel and of macOS.
Related: [lan-and-web-collection.md](lan-and-web-collection.md) (rows A1 to F7), [platform-maximum.md](platform-maximum.md) (L1 to L6, M1 to M10, W1 to W10), [ethernet-telemetry.md](ethernet-telemetry.md).
Dropped task ids in this file: 0653 is now 0685 and 0686; 0232 is postponed.

**The main results**

1. Linux gives many more values with no new right and no new packet. The largest holes are the counters of the IP, UDP and TCP layers, the neighbour table, the interrupts, and the traffic counts of the Wi-Fi station.
2. Some stored values have no base. `tcp_retrans` has no count of sent segments. `tx_retries` has no count of sent frames. Nobody can calculate a share later.
3. `check` reads ten kinds of values that a session does not store (section 4).
4. Eight old refusals change (section 5). Their reasons were "only some drivers", "rare", "no reader" or "too many bytes". The owner does not accept the first three. The last one goes away when a zero is not stored.
5. A Mac gives more than the plan M1 to M10 says: counters of ARP, IP, UDP and ICMP, the load of each CPU, and the activity of AirDrop on the radio. A normal program can read them.

## 1. How to read the tables

| Word | Meaning |
|---|---|
| collected | A session stores it. The cell names the field of the stored record |
| planned | An open task names it |
| missing | No task had it before this audit. `V` and a number: the row of section 3 |
| missing, no document | Windows only. No document of the repository says anything. Owner 2026-12-22: Windows waits, so nobody searched |
| impossible | The system does not give it to a normal program. The cell names the source |
| refused | It exists, but it needs a new right, shows private data, or disturbs the connection |

- Paths: `model.rs` is `crates/lw-model/src/model.rs`. `m/` is `crates/lw-model/src/model/`. `lw-model/` is `crates/lw-model/src/`. `sense/` is `crates/lw-sense/src/`. `run/` is `crates/lw-run/src/`. `check/` is `crates/lw-check/src/`.
- **macOS and Windows: no cell is "collected".** `linkwatch run` refuses to start there today. 0680 and 0681 are blocked: the owner said that Windows waits.
- "PM" is `platform-maximum.md`. "LW" is `lan-and-web-collection.md`. "CWInterface" is the public header `CoreWLAN/CWInterface.h` of the macOS 27 SDK.
- "Lab" is one Linux host, read on 2026-12-22 from `/proc` and `/sys` only. "Mac" is the development Mac with macOS 27.2, read by an unsigned program of a normal user. Both without a change. This text says only "present" or "absent" (section 6).

## 2. The tables

### 2.1 Link

| Value | Linux | macOS | Windows |
|---|---|---|---|
| Interface is there, is up, has a carrier | collected `model.rs:53`, `:55`, `:57` | planned 0678 M1 | planned 0680 W1 |
| Time of a link change, from the kernel | collected `m/rtnl_event.rs:14`, `:15` | planned 0678 M1 | planned 0680 W1 |
| Interface created or removed | collected `m/rtnl_event.rs:17`, `:19` | planned 0679 M8 | planned 0681 W9 |
| Operating state (for example "dormant": link, but no login yet) | missing V8 | impossible: no such field in `net/if_var.h` | missing, no document |
| Count of carrier changes | collected `m/run_counters.rs:33` | planned 0678 M1 (events) | missing, no document |
| Count of "link off" apart from "link on" | missing V9 | impossible: no such counter in `net/if_var.h` | missing, no document |
| Bytes received and sent | collected `model.rs:65`, `:66` | planned 0678 M1 | planned 0680 W1 |
| Packets received | collected `model.rs:201` | planned 0678 M1 | planned 0680 W1 |
| Packets sent | missing V19 | planned 0678 M1 | planned 0680 W1 |
| Multicast packets | missing V19 | missing V72 | missing, no document |
| Errors, received and sent | collected `m/run_counters.rs:35`, `:37` | planned 0678 M1 | planned 0680 W1 |
| Dropped packets, received and sent | collected `m/run_counters.rs:39`, `:41` | missing V72 | missing, no document |
| Packets that wait or drop in the queue of this host | planned 0651 | missing V72 (drops only) | missing, no document |
| A transmit queue that hangs | planned 0650 | impossible: PM 3.2, row L2 | impossible: PM 3.2, row L2 |
| Interrupt moderation, length of the rings | missing V44 | impossible: only a kernel interface (`IONetworkController.h`) | missing, no document |
| Counters of the driver with their own names | missing V45 | impossible: no public header found | missing, no document |
| MTU | planned 0670 | missing V72 | missing, no document |
| Own MAC: hardware or random | missing V6 | missing V74 | missing, no document |
| Adapter, driver, kernel version | planned 0662 | missing V84 | missing, no document |
| Version of the firmware | missing V27 | missing V84 | missing, no document |
| The driver restarted the adapter | collected `m/host_alert.rs:22` | planned 0679 M8 | planned 0681 W9 |
| Count of bridges, container and VPN interfaces | missing V8 | missing V73 | missing, no document |

### 2.2 Address

| Value | Linux | macOS | Windows |
|---|---|---|---|
| IPv4 address and prefix length | collected `model.rs:59`, `:61` | planned 0679 M6 | planned 0681 W10 |
| Count of IPv4 addresses of one interface | planned 0677 | missing V74 | missing, no document |
| IPv6 address and state of the path | collected `m/ipv6_fields.rs:70`, `:41` | planned 0679 M6 | planned 0681 W10 |
| A failed duplicate check of IPv6 | collected `m/ipv6_fields.rs:75`; the case of a deleted address: planned 0670 | missing V74 | missing, no document |
| Scope, origin and age of an IPv6 address | planned 0670 | missing V74 | missing, no document |
| Address added or removed, with the time | collected `m/rtnl_event.rs:20`, `:21` | planned 0678 M1 | planned 0680 W1 |
| Lease: server, start, length, renewal times | collected `m/lease.rs:78`, `:85`, `:88`, `:90`, `:92` | planned 0679 M6 | planned 0681 W10 |
| Renewals, MTU option, "the lease names another router" | planned 0670 | missing V74 | missing, no document |
| Other lease options (time server, domain, extra routes): present or not | missing V7 | missing V74 | missing, no document |
| Duplicate IPv4 address, from the network manager | collected `lw-model/manager_event.rs:119` (reason 64) | missing V70 (`dupips`) | missing, no document |
| Duplicate IPv4 address, by an own test | refused: `CAP_NET_RAW` (LW B10) | refused: raw frames need root | missing, no document |
| Reply time of the DHCP server | refused: own request can disturb the lease (LW B12) | refused: as Linux | refused: as Linux |

### 2.3 Neighbours and ARP

| Value | Linux | macOS | Windows |
|---|---|---|---|
| MAC of the router: another one than before | collected `m/rtnl_event.rs:60` (hash), `m/target.rs:15` | refused: entitlement of Apple (PM D2) | planned 0681 W10 |
| The kernel finds the router, or not | collected `m/rtnl_event.rs:26`, `:28` | impossible: a normal program gets an empty IPv4 list | missing, no document |
| Count of devices that answer | collected `m/observer_samples.rs:106`, `:107`, `:108`, `:109` | planned 0690 | missing, no document |
| Devices of the home: IP, MAC, name, maker, first and last seen | planned 0690 | planned 0690. **IP with MAC: impossible for a normal program** (6.2); names: possible | missing, no document (0690: later) |
| Count of neighbour entries for each state | missing V1 | impossible: as above | missing, no document |
| Failed searches, table full, thrown packets | missing V2 | missing V70 | missing, no document |
| ARP requests and replies, sent and received | impossible: the kernel has no such counter (`net/core/neighbour.c`) | missing V70 | missing, no document |
| IPv6 routers on the link | planned 0671 | missing V73 | missing, no document |
| Name and port of the switch (LLDP) | refused: `CAP_NET_RAW`; it also names a device | refused: raw frames need root | missing, no document |

### 2.4 Route

| Value | Linux | macOS | Windows |
|---|---|---|---|
| Default gateway, IPv4 and IPv6 | collected `model.rs:64`, `m/ipv6_fields.rs:78` | planned 0679 M6 | planned 0681 W10 |
| Default route added, changed or removed, with the time | collected `m/rtnl_event.rs:23`, `:24` | planned 0678 M1 | planned 0680 W1 |
| A VPN is up; the default route goes through it | collected `m/observer_samples.rs:42`, `:45` | planned 0679 M6 | planned 0681 W10 |
| Count of default routes, and two with the same metric | missing V3 | missing V73 | missing, no document |
| Protocol, preference and lifetime of a route | planned 0671 | missing V73 | missing, no document |
| Count of policy rules | missing V4 | impossible: no equal function in `net/route.h` | missing, no document |
| Reverse path filter; this host forwards packets | missing V5 | missing V73 (forwarding only) | missing, no document |

### 2.5 DNS

| Value | Linux | macOS | Windows |
|---|---|---|---|
| Time and error of our question | collected `model.rs:158` | planned 0678 | planned 0680 |
| Class of the server; the server that was used | collected `model.rs:161`, `:171` | planned 0678 | planned 0680 |
| Kind of answer | collected `model.rs:165` | planned 0678 | planned 0680 |
| What the answer held (count, TTL, flags) | planned 0672 | planned 0672 | planned 0672 |
| Invented addresses; a box that answers for each address | planned 0672 | planned 0672 | planned 0672 |
| DNS servers of the lease | collected `m/lease.rs:82` | planned 0679 M6 | planned 0681 W10 |
| Servers that linkwatch leaves out | planned 0667 | missing V74 | missing, no document |
| The host uses encrypted DNS, or DNSSEC | missing V63 | missing V83 | missing, no document |
| Cache hits and failed checks of the local resolver | missing V64 | impossible: no public header found | missing, no document |
| Site of the public resolver ("another site than before") | missing V65 | missing V65 | missing, no document |
| Which resolver the outside world sees | refused: new third party (LW C6) | refused: as Linux | refused: as Linux |

### 2.6 Transport

| Value | Linux | macOS | Windows |
|---|---|---|---|
| Time and error of our TCP connection | collected `model.rs:156` | planned 0678 | planned 0680 |
| RTT and repeats of our own socket, from the kernel | planned 0642 | planned 0679 M9 | planned 0680 W4 |
| Delay of this host inside a probe | planned 0641 | missing V81 | missing, no document |
| Who refused a probe; late answers; TTL | planned 0668 | planned 0668 (late answers, TTL) | planned 0668 (late answers) |
| Which target failed; time of each target | planned 0669 | planned 0669 | planned 0669 |
| Echo answers with a wrong token | missing V18 | missing V18 | missing V18 |
| TCP: repeated segments of the host | collected `m/run_counters.rs:61` | root only: else `net.inet.tcp.stats` gives zeros (MF16) | possible: `GetTcpStatisticsEx2` (WF17) |
| TCP: segments sent and received, resets, failed connections | missing V13 | root only, as above | possible, as above (WF17) |
| TCP: time-outs, repeated SYN, full queues | missing V14 | root only, as above | possible, as above (WF17) |
| UDP: receive buffer full | collected `m/run_counters.rs:64` | missing V71 | missing, no document |
| UDP: other errors, no port, send buffer full | missing V12 | missing V71 | missing, no document |
| ICMP: errors received | collected `m/run_counters.rs:58` | missing V71 | missing, no document |
| ICMP: "unreachable", "redirect", "time exceeded" for each type | missing V11 | missing V71 | missing, no document |
| IP: thrown packets, no route, wrong checksum, congestion mark | missing V10 | missing V71 | missing, no document |
| IPv6 error counters | planned 0677 | missing V71 | missing, no document |
| Multicast groups of the host, version of the querier | missing V19 | missing V71 (counters only) | missing, no document |
| Sockets in use, memory of TCP | missing V15 | missing V71 (buffers) | missing, no document |
| Table of connections: used and limit | missing V16 | impossible: no equal table for a normal program | missing, no document |
| Packets that our own sockets lost | missing V17 | impossible: no such option in `sys/socket.h` | missing, no document |
| TCP settings: congestion control, buffer limits | missing V18 | missing V73 | missing, no document |
| List of the connections of other programs | refused: shows who talks to whom | refused: as Linux | refused: as Linux |

### 2.7 Wi-Fi and Bluetooth

| Value | Linux | macOS | Windows |
|---|---|---|---|
| Name and BSSID of the access point | collected `m/wifi.rs:12`, `:14` | refused: location permission (PM D1) | refused: location (PM D4) |
| Signal, and its average | collected `m/wifi.rs:22`, `:24` | planned 0679 M4 (signal) | planned 0681 W2 |
| Signal of each antenna | collected `m/wifi.rs:63` | impossible: no method in CWInterface | missing, no document |
| Average for each antenna | missing V32 | impossible: no method in CWInterface | missing, no document |
| Signal of the acknowledgement and of the beacon | planned 0685 L4 | impossible: no method in CWInterface | missing, no document |
| Noise | collected `m/wifi.rs:80` | planned 0679 M4 | impossible: PM 5.3 |
| Channel, frequency, width | collected `m/wifi.rs:16`, `:18`, `:20` | planned 0679 M4 | planned 0681 W2 |
| Centre frequency, transmit power | planned 0673 | missing V76 (power) | missing, no document |
| Link rate, both directions | collected `m/wifi.rs:26`, `:28` | planned 0679 M4 (sent) | planned 0681 W2 |
| MCS, streams and width of the sent rate | collected `m/wifi.rs:44`, `:47`, `:51` | impossible: no method in CWInterface | missing, no document |
| MCS, streams, width and guard time of the received rate | missing V31 | impossible: no method in CWInterface | missing, no document |
| Expected throughput | collected `m/wifi.rs:54` | impossible: no method in CWInterface | missing, no document |
| Repeated and failed frames | collected `m/wifi.rs:31`, `:33` | impossible: PM 4.5 | planned 0681 W7 |
| Frames and bytes of the station, both directions | missing V30 | impossible: no method in CWInterface | planned 0681 W7 |
| Lost beacons; received beacons | collected `m/wifi.rs:35`, `:57` | impossible: PM 4.5 | impossible: PM 5.3 |
| Frames with a wrong checksum; thrown frames | collected `m/wifi.rs:69`, `:60` | impossible: no method in CWInterface | planned 0681 W7 |
| Connected time, idle time | collected `m/wifi.rs:37`, `:66` | impossible: no method in CWInterface | missing, no document |
| Frames for each priority class | missing V34 | impossible: no method in CWInterface | missing, no document |
| Airtime of the station | missing V35 | impossible: no method in CWInterface | missing, no document |
| Flags of the connection (WMM, protected frames, short slot) | missing V33 | impossible: no method in CWInterface | missing, no document |
| Power save | collected `m/wifi.rs:40` | impossible: PM 4.5 | planned 0681 W6 |
| Channel busy, own receive and send time | collected `m/wifi.rs:84`, `:86`, `:88` | refused: only an undocumented key (PM 7) | impossible: PM 5.3 |
| Channel: second half busy, own network, time of scans | missing V36 | impossible: no method in CWInterface | impossible: PM 5.3 |
| Who uses the air (monitor mode) | planned 0559 | refused: raw frames need root | missing, no document |
| Notices of the radio: beacon loss, packet loss | planned 0649 | planned 0679 M4 (quality changed) | missing, no document |
| Access points in range | collected `m/wifi.rs:115`, `:118`, `:125` | missing V77 | missing, no document |
| Load that an access point reports | collected `m/wifi.rs:141`, `:144` | impossible: PM 4.2, trap 6 | missing, no document |
| Beacon interval, 802.11k/v/r, second channel | planned 0673 | missing V77 | missing, no document |
| A scan runs: our own, or of another program | collected `model.rs:186`, `:190` | missing V77 | planned 0681 W6 |
| Disconnect, with the reason | collected `model.rs:301` | impossible: PM 4.5 | refused: needs a capability (PM D4) |
| A refused connection, with the code | planned 0673 | impossible: no method in CWInterface | missing, no document |
| Another access point; another channel | collected `model.rs:250`, `:260` | planned 0679 M4 (channel); time of a roam: missing V76 | planned 0681 W6 |
| New width and start notice of a channel switch | planned 0673 | impossible: no method in CWInterface | missing, no document |
| Codes and roam time of `wpa_supplicant` | planned 0677 | impossible: no such program | impossible: no such program |
| Country rules: "world" and "the access point names another country" | planned 0673 | refused: permission (PM 4.4) | missing, no document |
| A change of the country rules, with its cause | missing V37 | missing V76 (only "it changed") | missing, no document |
| Channel needs a radar check; state of the check; power limit | missing V38 | impossible: no method in `CWChannel.h` | missing, no document |
| Another interface on the same radio (access point, direct, AirDrop) | missing V39 | missing V75 | missing, no document |
| Radio switched off | collected `m/run_counters.rs:89` | missing V76 | missing, no document |
| Bluetooth: on, count of connections, bytes | missing V40, V40b | refused: Bluetooth permission (section 7, D3) | missing, no document |

### 2.8 Cable

| Value | Linux | macOS | Windows |
|---|---|---|---|
| Speed and duplex | collected `m/run_counters.rs:46`, `:49` | planned 0678 M1 | planned 0680 W1 (speed) |
| Frames with a wrong checksum | collected `m/run_counters.rs:43` | missing V85 | missing, no document |
| Other receive errors: length, alignment, overrun, no buffer | missing V41 | missing V85 | missing, no document |
| Send errors for each kind, collisions | missing V42 | missing V72 (collisions) | missing, no document |
| Modes of the partner, energy saving (EEE) | planned 0221 | missing V82 (EEE only) | missing, no document |
| Pause frames | planned 0686 L6 | missing V82 (only "allowed") | missing, no document |
| Signal quality of the cable, reason of "no link", count of link losses in the PHY | missing V43 | impossible: no public header found | missing, no document |
| Cable test | refused: it stops the link (0221, D5) | impossible: no public header found | missing, no document |
| Light power and heat of an optical module | missing V57 | impossible: no public header found | missing, no document |

### 2.9 Router

| Value | Linux | macOS | Windows |
|---|---|---|---|
| State, error and uptime of the internet connection | collected `m/observer_samples.rs:61`, `:63`, `:65` | missing V81 | missing, no document |
| Speed of the line, access type, state of the line | collected `m/observer_samples.rs:67`, `:69`, `:57`, `:59` | missing V81 | missing, no document |
| Traffic of the line, bytes and packets per second | collected `m/observer_samples.rs:71`, `:73`, `:75`, `:77` | missing V81 | missing, no document |
| Raw totals, and a reset of a counter | planned 0667 | missing V81 | missing, no document |
| Class of the outside address (NAT behind NAT), as the router sees it | missing V50 | missing V50 | missing, no document |
| NAT on; kind of connection; "disconnect when idle" | missing V51 | missing V51 | missing, no document |
| Count of open port rules | missing V52 | missing V52 | missing, no document |
| IPv6 firewall on; may a program open it | missing V53 | missing V53 | missing, no document |
| Restart number of the router (`BOOTID`) | missing V54 | missing V54 | missing, no document |
| CPU, memory, heat, log, clients of the access point | planned 0233 (blocked: no router for the test) | missing V81 | missing, no document |
| Signal and errors of the access line (cable, DSL, fibre, LTE) | planned 0234 (blocked) | missing V81 | missing, no document |
| The web pages of the router | refused: no stable format (`docs/ROADMAP.md`) | refused: as Linux | refused: as Linux |

### 2.10 Internet

| Value | Linux | macOS | Windows |
|---|---|---|---|
| Time and loss to the router, the provider and the internet | collected `model.rs:151`, `:153`, `:154` | planned 0678 M2 | planned 0680 W3 |
| The same with IPv6 | collected `m/ipv6_fields.rs:24`, `:27` | planned 0678 M2 | planned 0680 W3 |
| Result of the search for the provider hop | planned 0669 | planned 0669 | planned 0669 |
| Hops of the path | collected `model.rs:359` | missing V81 | missing, no document |
| Path MTU | collected `m/trace.rs:160` (level `deep`); each level: planned 0643 | missing V81 | missing, no document |
| Public address changed; its class | collected `lw-model/public_addr.rs:45`, `:46` | missing V81 | missing, no document |
| Kind of NAT: does each target get another port | missing V55 | missing V55 | missing V55 |
| Speed, download | collected `m/speed.rs:15` | missing V81 | missing, no document |
| Speed, upload | planned 0232 | missing V81 | missing, no document |
| Stages of the speed test | planned 0674 | planned 0674 | planned 0674 |
| Captive portal; metered connection | planned 0674 | missing V83 | missing, no document |
| A small web request | planned 0675 (off by default) | planned 0675 | planned 0675 |
| The host uses a proxy | missing V63 | missing V83 | missing, no document |
| Name of the provider | refused: a third party gets the address (section 7, D2) | refused: as Linux | refused: as Linux |

### 2.11 CPU and interrupts

| Value | Linux | macOS | Windows |
|---|---|---|---|
| Load of all CPUs, load average | collected `m/observer_samples.rs:10`, `:12` | planned 0679 M5 | planned 0681 W8 |
| Load of the busiest CPU; interrupt, waiting and stolen time | missing V20 | missing V78 (no interrupt time) | missing, no document |
| Time in which programs waited for the CPU (PSI) | collected `m/run_counters.rs:78` | impossible: no public header found | missing, no document |
| PSI `full`; packets that the CPU left for later (`time_squeeze`) | planned 0677 | impossible: no public header found | missing, no document |
| Packets that the CPU queue dropped | collected `m/run_counters.rs:67` | missing V71 (buffers only) | missing, no document |
| Network work for each CPU (soft interrupts) | missing V21 | impossible: no public header found | missing, no document |
| Interrupts of the adapter, and on which CPU | missing V22 | impossible: no public header found | missing, no document |
| Programs that wait for a CPU | missing V23 | missing V78 | missing, no document |
| Clock rate, now and largest | collected `m/run_counters.rs:95`, `:98` | impossible: no public header found | planned 0681 W8 (`MhzLimit`) |
| Rule for the clock rate; deepest sleep of the CPU | missing V24 | impossible: no public header found | missing, no document |
| CPU slowed down by heat | collected `m/run_counters.rs:101`, `:104` | planned 0679 M5 | planned 0681 W8 |
| linkwatch itself: CPU time, time in the queue | missing V25 | missing V78 | missing, no document |
| A tick came late | collected `model.rs:182` | planned 0678 | planned 0680 |
| This is a virtual machine | missing V27 | missing V27 | missing V27 |

### 2.12 Memory

| Value | Linux | macOS | Windows |
|---|---|---|---|
| Used and free memory | collected `m/observer_samples.rs:14`, `:16` | planned 0679 M5 | planned 0681 W8 |
| Pressure on the memory | collected `m/run_counters.rs:84` | planned 0679 M5 | planned 0681 W8 |
| Pages to and from the swap | collected `m/run_counters.rs:72`, `:75` | planned 0679 M5 | missing, no document |
| Swap used and total | missing V26 | missing V78 | missing, no document |
| The kernel stopped a program (no memory) | collected `m/run_counters.rs:69` | impossible: no public header found | missing, no document |
| linkwatch itself: memory | missing V25 | missing V78 | missing, no document |
| Memory errors (ECC) | refused: out of scope; absent on the lab | refused: out of scope | refused: out of scope |

### 2.13 Disk

A slow disk can delay the records. It cannot change the network. So this group is short.

| Value | Linux | macOS | Windows |
|---|---|---|---|
| Free space | collected `m/observer_samples.rs:18` | missing V80 | missing, no document |
| The disk is almost full: records can stop | collected `model.rs:284` | missing V80 | missing, no document |
| Time in which programs waited for the disk (PSI) | collected `m/run_counters.rs:81` | impossible: no public header found | missing, no document |
| Waiting time of the disk with the session | missing V28 | missing V80 | missing, no document |
| Errors of the file system | missing V28 | impossible: no public header found | missing, no document |
| Health of the disk (SMART, NVMe) | refused: administrator, and out of scope | refused: as Linux | refused: as Linux |

### 2.14 Power

| Value | Linux | macOS | Windows |
|---|---|---|---|
| Battery or mains | collected `m/observer_samples.rs:35`, `m/run_counters.rs:92` | planned 0679 M5 | planned 0681 W8 |
| Battery level | missing V46 | missing V79 | planned 0681 W8 |
| Power profile | collected `m/observer_samples.rs:38` | missing V79 (Low Power Mode) | missing, no document |
| Voltage too low (Raspberry Pi) | collected `m/observer_samples.rs:22` | impossible: no such device | impossible: no such device |
| Sleep of the host: start and length | collected `model.rs:274` | planned 0678 M3 | planned 0680 W5 |
| What woke the host | refused: names of programs and devices | refused: as Linux | refused: as Linux |

### 2.15 Heat

| Value | Linux | macOS | Windows |
|---|---|---|---|
| Highest temperature of the host | collected `m/observer_samples.rs:20` | impossible: PM 4.5 | impossible: PM 5.3 |
| Temperature of the Wi-Fi and cable adapter, apart | missing V48 | impossible: PM 4.5 | impossible: PM 5.3 |
| Heat class; the system slows down | collected `m/observer_samples.rs:25` | planned 0679 M5 | planned 0681 W8 |
| Step of a cooling device | missing V49 | impossible: no public header found | missing, no document |

### 2.16 USB and PCIe

| Value | Linux | macOS | Windows |
|---|---|---|---|
| A device came or went, with the time | collected `m/sentinels.rs:40` | planned 0679 M8 | planned 0681 W9 |
| Errors of the PCIe line of the adapter | collected `m/run_counters.rs:113` | impossible: only a kernel interface (`IOPCIDevice.h`) | missing, no document |
| Speed and width of the PCIe line, now and largest | missing V56 | refused: only an undocumented key | missing, no document |
| The adapter may sleep: rule, state, time asleep | planned 0686 L5 (rule, USB); the rest: missing V47 | impossible: no public header found | missing, no document |
| Power saving of the PCIe line (ASPM, clock) | missing V47 | impossible: no public header found | missing, no document |
| USB: speed, version, port took too much power | planned 0686 L5 (power); the rest: missing V47 | missing V84 | missing, no document |

### 2.17 Clock

| Value | Linux | macOS | Windows |
|---|---|---|---|
| Two clocks in each record | collected `model.rs:194`, `:434` | planned 0678 M3 | planned 0680 W5 |
| The clock jumped | collected `model.rs:270` | planned 0678 M3 | planned 0680 W5 |
| The clock is correct: yes or no | collected `m/observer_samples.rs:27` | planned 0679 M10 | impossible: PM 5.3 |
| Offset, and largest error | planned 0667 | planned 0679 M10 | impossible: PM 5.3 |
| Correction of the rate; kind and distance of the time source; leap second | missing V61 | missing V79 (rate) | missing, no document |
| Clock source of the kernel, and its change | missing V60 | impossible: no public header found | missing, no document |

### 2.18 System log

| Value | Linux | macOS | Windows |
|---|---|---|---|
| Firmware restart, USB loss, USB reset, transmit time-out, no memory, supplicant, DHCP | collected `m/log_fact.rs:16`, `:18`, `:20`, `:22`, `:24`, `:26`, `:28` (level `diagnose`) | refused: administrator, 16.4 s to read 60 s (PM 7) | refused: more rights (PM 7) |
| Connection table full, neighbour table full, bad clock source, low voltage, PCIe error, lost interrupt, stopped CPU, file system error | missing V62 | refused: as above | refused: more rights (PM 7) |
| The log was not read, and why | collected `m/log_fact.rs:30` | refused: as above | refused: as above |

<!-- counts:begin -->
### 2.19 Counts

Rows: 209. A cell with two states counts as its first one.

| | Linux | macOS | Windows |
|---|---|---|---|
| collected | 86 | 0 | 0 |
| planned | 41 | 54 | 54 |
| missing | 70 | 79 | 3 |
| missing, no document | 0 | 0 | 125 |
| impossible | 1 | 56 | 11 |
| refused | 11 | 20 | 16 |

`missing` counts cells, not values: one row of section 3 can answer more than one cell. Section 3 has 79 rows.
<!-- counts:end -->

## 3. The missing values

Rules for each value: section 1 of `lan-and-web-collection.md`. Three states, an optional field, no probe in the tick, and one rule for the evidence bundle.

- **Right:** "none" means that a normal user can read it, and that the unit of today permits it (section 3.0).
- **Load:** the time of one read. "Lab" and "Mac" are measured values (section 6). "Not measured" means that nobody ran it.
- **Bytes per day** are estimates before compression. One number each 10 s is about 0.2 MB. One number each 60 s is about 0.04 MB. The store packs about 11 to 1. A plain day has 120.6 MB (`ethernet-telemetry.md:89`).
- **Sum for Linux:** about 10 MB per day (estimate), which is 8 % more. V45 adds up to 3.5 MB. After compression all are about 1.2 MB.
- **Encoding:** a counter that is 0, or that did not change, is left out. The first record of a run always has it. So "0" and "not read" stay apart. An error counter then costs almost nothing on a healthy day: "~0".
- **Size:** XS to M, for code and tests.
- **Proposal:** each row is "now" if the last column does not say something else.

### 3.0 What the systemd unit permits

The kernel is one gate. `deploy/linkwatch.service` is the second one. A reader that works in a shell can fail in the service.

| Line of the unit | Effect on this list |
|---|---|
| `RestrictAddressFamilies=AF_INET AF_INET6 AF_NETLINK AF_UNIX` (`:46`) | No Bluetooth socket. So V40 counts in `/sys`, and the bytes need decision D3 |
| `ProtectClock=yes` (`:29`) | It blocks `adjtimex`, also for a read that the kernel permits [K28][C3]. So V61 uses the time service, not the kernel call |
| `AmbientCapabilities=CAP_NET_ADMIN` (`:21`) | It is there for Wi-Fi scans. V57 can use it. A host that removes the line gets "not read", reason `permission` |
| `SystemCallFilter=@system-service` (`:38`) | It has `ioctl`, `getsockopt` and netlink. Not run for each reader |

### 3.1 Linux: neighbours, routes, addresses → 0682

| # | Value | Source | Right | Load | Bytes per day | Private data; what the raw form adds | Size | Proposal |
|---|---|---|---|---|---|---|---|---|
| V1 | Count of neighbour entries for each state, path and family | `RTM_GETNEIGH` dump, states `NUD_*` [K1][K2] | none | 1 dump each 60 s; not measured | 0.2 MB | A count only. Raw: who is at home. That is 0690 | S | 0682 |
| V2 | Failed searches, thrown packets, "table full"; entries against the limit `gc_thresh3` | `/proc/net/stat/arp_cache`, `ndisc_cache` [K1] | none | 142 µs (lab) | ~0; entries 0.04 MB | None | XS | 0682 |
| V3 | Count of default routes; two with the lowest metric. Today only `check` reads it (`check/host.rs:211`) | `/proc/net/route`, `ipv6_route` | none | 145 µs (lab) | on a change: ~0 | None | XS | 0682 |
| V4 | Count of policy rules | `RTM_GETRULE` dump [K3] | none | 1 dump each 60 s; not measured | on a change: ~0 | None | XS | 0682 |
| V5 | `rp_filter` and `ip_forward`. Only in `check` today (`check/host.rs:65`) | `/proc/sys/net/ipv4/` [K4] | none | not measured; 3 files | on a change: ~0 | None | XS | 0682 |
| V6 | Kind of the own MAC: hardware, random, set by a program. Only in `check` today (`check/host.rs:168`) | `addr_assign_type` [K5] | none | 1 file | on a change: ~0 | A class. Raw: it identifies the device | XS | 0682 |
| V7 | Lease options that are present: time server, domain, extra routes (count) | The lease files that `sense/lease.rs` reads today | none | free | with the lease: ~0 | "Present" and a count. Raw: the domain can name the provider or a company | S | 0682 |
| V8 | Operating state of the link; count of virtual interfaces for each kind | `operstate` [K5], `IFLA_INFO_KIND` | none | free: message of today | on a change: ~0 | A count. No name: it can hold the name of a VPN | S | 0682 |

### 3.2 Linux: packet counters of the host → 0683

| # | Value | Source | Right | Load | Bytes per day | Private data; what the raw form adds | Size | Proposal |
|---|---|---|---|---|---|---|---|---|
| V10 | IP: `InDiscards`, `OutDiscards`, `OutNoRoutes`, `InNoRoutes`, header and checksum errors, `InCEPkts` | `/proc/net/snmp`, `netstat` [K6][K7] | none | 0 more for `snmp`: read today. `netstat` 282 µs (lab) | ~0 | None | XS | 0683 |
| V11 | ICMP received and sent for each error type | `/proc/net/snmp` | none | read today | ~0 | None | XS | 0683 |
| V12 | UDP: `InErrors`, `NoPorts`, `SndbufErrors`, `InCsumErrors` | `/proc/net/snmp` | none | read today | 0.1 MB (`NoPorts`) | None | XS | 0683 |
| V13 | **TCP: `OutSegs`, `InSegs`**, `AttemptFails`, `EstabResets`, `OutRsts`, `CurrEstab`. The first one is the base of `tcp_retrans` | `/proc/net/snmp` | none | read today | 0.8 MB | None: sums of all programs | XS | 0683 |
| V14 | TCP: `TCPTimeouts`, `TCPSynRetrans`, `TCPLostRetransmit`, `ListenDrops`, `TCPBacklogDrop`, `TCPRcvQDrop`, `TCPAbortOnTimeout`, `TCPAbortOnMemory`, `TCPOFOQueue` | `/proc/net/netstat` [K6] | none | with V10 | 0.4 MB | None | XS | 0683 |
| V15 | Sockets in use, in `TIME-WAIT`, memory of TCP and UDP | `/proc/net/sockstat`, `sockstat6` | none | 43 µs (lab) | each 60 s: 0.2 MB | None | XS | 0683 |
| V16 | Table of connections: count and limit. Only in `check` today (`check/host.rs:270`) | `nf_conntrack_count`, `nf_conntrack_max` [K8] | none | 46 µs (lab) | each 60 s: 0.04 MB | None | XS | 0683 |
| V17 | **Packets that our own probe sockets lost.** It separates "the network lost it" from "this host lost it" | `SO_MEMINFO`, field `SK_MEMINFO_DROPS` [K9] | none | 1 call per socket; not measured | ~0 | None | S | 0683 |
| V18 | TCP settings, one time per run: congestion control, buffer limits, ECN. And a count of echo answers with a wrong token (LW A7) | `/proc/sys/net/ipv4/tcp_*` [K4]; own socket | none | one time; free | ~0 | None | XS | settings 0683; answers: add to 0668 |
| V19 | Packets sent; multicast and broadcast received; count of multicast groups; version of the querier | `statistics/tx_packets`, `multicast` [K10]; `/proc/net/igmp` [K11]; `IpExt` | none | 46 µs (lab) and 2 files | 0.6 MB | A count. Raw: a group address can show which program or device type is there | S | 0683 |

### 3.3 Linux: CPU, interrupts, linkwatch itself → 0684

| # | Value | Source | Right | Load | Bytes per day | Private data; what the raw form adds | Size | Proposal |
|---|---|---|---|---|---|---|---|---|
| V20 | **Load of the busiest CPU**; share of soft interrupts, interrupts, waiting for the disk, stolen time | `/proc/stat` [K12] | none | 89 µs (lab); the file is read today | 1.0 MB | None | S | 0684 |
| V21 | Network soft interrupts: sum, and the share of the busiest CPU | `/proc/softirqs` [K12] | none | 48 µs (lab) | 0.6 MB | None | XS | 0684 |
| V22 | **Interrupts of each measured adapter**: count, busiest CPU, share of that CPU | `/proc/interrupts` with `device/msi_irqs` [K12][K13] | none | 378 µs (lab): the most costly file here | each 10 s: 1.0 MB for two adapters | None. No name of another device | S | 0684 |
| V23 | Programs that run, and that wait for the disk | `/proc/stat`: `procs_running`, `procs_blocked` | none | with V20 | 0.2 MB | None | XS | 0684 |
| V24 | Rule for the clock rate; exit time of the deepest sleep that is on | `cpufreq/scaling_governor`; `cpuidle` [K14] | none | not measured; few files, each 60 s | on a change: ~0 | None | XS | 0684 |
| V25 | **linkwatch itself**: CPU time, time in the queue for a CPU, memory, forced switches | `/proc/self/schedstat` [K15], `stat`, `status` | none | 90 µs (lab) without `schedstat` | 0.8 MB | None | S | 0684 |
| V26 | Swap used and total | `/proc/meminfo` | none | read today | each 60 s: 0.04 MB | None | XS | 0684 |
| V27 | This is a virtual machine; version of the firmware of each adapter | `hypervisor` flag of `/proc/cpuinfo`; macOS `kern.hv_vmm_present`; `ETHTOOL_GDRVINFO` [K21] | none | one time | ~0 | None | XS | add to 0662 |
| V28 | Waiting time of the disk with the session; count of file system errors | `/proc/diskstats` [K16]; `/sys/fs/ext4/*/errors_count` | none | 88 µs (lab) | each 60 s: 0.08 MB | None. No name of the disk | S | 0684 |

`/proc/pressure/irq` is absent on the lab. A kernel that has it gives the time that interrupts took away [K17]. Read it with V20 when the file is there.

### 3.4 Linux: Wi-Fi and Bluetooth → 0685

| # | Value | Source | Right | Load | Bytes per day | Private data; what the raw form adds | Size | Proposal |
|---|---|---|---|---|---|---|---|---|
| V30 | **Frames and bytes of the station, both directions.** The base of `tx_retries` and `tx_failed` | `NL80211_STA_INFO_TX_PACKETS`, `RX_PACKETS`, `TX_BYTES64`, `RX_BYTES64` [K18] | none | 0 more: the answer of today has them | each 10 s: 0.9 MB | None | XS | 0685 |
| V31 | MCS, streams, width, guard time of the received rate | `NL80211_STA_INFO_RX_BITRATE` [K18]; today only the sent rate is parsed (`sense/wifi/rate_info.rs:34`) | none | 0 more | 0.5 MB | None | XS | 0685 |
| V32 | Average signal of each antenna | `CHAIN_SIGNAL_AVG` [K18] | none | 0 more | 0.3 MB | None | XS | 0685 |
| V33 | Flags of the connection: WMM, protected frames, short slot, DTIM | `STA_FLAGS`, `BSS_PARAM` [K18] | none | 0 more | on a change: ~0 | None | XS | 0685 |
| V34 | Repeated and failed frames for each priority class | `TID_STATS` [K18] | none | 0 more; the answer is longer | 4 classes, each 60 s: 0.4 MB | None | S | 0685 |
| V35 | Airtime of the station | `TX_DURATION`, `RX_DURATION` [K18] | none | 0 more | 0.4 MB | None | XS | 0685; "missing" when the driver does not fill it |
| V36 | Second half of the channel busy; time of the own network; time of scans | `NL80211_SURVEY_INFO_TIME_EXT_BUSY`, `TIME_BSS_RX`, `TIME_SCAN` [K18] | none | 0 more | 0.6 MB | None | XS | 0685 |
| V37 | A change of the country rules: cause and kind, no country | group `regulatory` of nl80211 [K18] | none | free: a notice | ~0 | A class. Raw: the country | XS | 0685 |
| V38 | Channel needs a radar check; state of the check; power limit | `NL80211_CMD_GET_WIPHY`, frequency attributes [K18] | none | 1 long answer, on a channel change only; not measured | ~0 | None | S | 0685 |
| V39 | Count and kind of other interfaces on this radio; do they use another channel | `NL80211_CMD_GET_INTERFACE` [K18] | none | 1 dump each 60 s; not measured | on a change: ~0 | A count and a kind | XS | 0685 |
| V40 | Bluetooth: adapter there, count of connections. **It shares the 2.4 GHz band with Wi-Fi** | `/sys/class/bluetooth`: one entry for the adapter, one for each connection. The name holds a number, no address [K19] | none | 1 folder each 10 s; not measured | on a change: ~0 | A count. Raw: the address shows which device a person carries. It is not in this source | XS | 0685 |
| V40b | Bluetooth: bytes and errors over time | `HCIGETDEVINFO` on a Bluetooth socket [K19] | none in the kernel. **The unit blocks the socket family** | 1 call each 10 s; not measured | 0.5 MB | Sums only | S | later: decision D3 |

### 3.5 Linux: cable, bus, heat, battery → 0686

| # | Value | Source | Right | Load | Bytes per day | Private data; what the raw form adds | Size | Proposal |
|---|---|---|---|---|---|---|---|---|
| V9 | Count of "link off" | `carrier_down_count` [K5] | none | 36 µs (lab) | ~0 | None | XS | 0686 |
| V41 | Receive errors: length, alignment, overrun, FIFO, no buffer. Alignment is read today and thrown away (`sense/run_counters/link.rs:25`) | `statistics/rx_*` [K10] | none | 5 files per path | ~0 | None | XS | 0686; changes LW F6 |
| V42 | Send errors: aborted, carrier, FIFO, window; collisions | `statistics/tx_*` [K10] | none | 5 files per path | ~0 | None | XS | 0686 |
| V43 | Signal quality, reason of "no link", count of link losses in the PHY | `ETHTOOL_MSG_LINKSTATE_GET` [K20] | none | 1 call each 60 s; not measured | ~0 on most cards | None | S | 0686, after 0221 E3 (same socket) |
| V44 | Interrupt moderation; length of the rings | `COALESCE_GET`, `RINGS_GET` [K20] | none | one time and after a driver restart | ~0 | None | S | 0686 |
| V45 | Counters of the driver with their own names, for example receive errors of the radio firmware | `ETHTOOL_GSTATS`, `GSTRINGS`: allowed for each user [K21] | none | not measured. Some drivers ask the firmware: measure first | changed ones each 60 s, at most 64: up to 3.5 MB | The names come from the driver, not from a person | M | 0686, own step, after the load is measured |
| V56 | PCIe line: speed and width, now and largest | `current_link_speed`, `max_link_speed`, `*_width` [K22] | none | 48 µs per file (lab) | on a change: ~0 | None | XS | 0686 |
| V46 | Battery level in per cent, and "charges" | `power_supply/*/capacity` [K23] | none | not measured: absent on the lab | each 60 s, on a change: ~0 | A number | XS | 0686 |
| V47 | Sleep of the adapter: state and time asleep; ASPM rule, `clkpm`; USB speed, version, automatic sleep | `power/runtime_*` [K24], `link/*` [K22], USB files [K25] | none | few files each 60 s | on a change: ~0; time asleep 0.08 MB | None | S | 0686. `power/control` of USB stays in 0653 |
| V48 | **Temperature of each measured adapter.** Today only the highest value of all chips is stored (`sense/host/sys.rs:27`) | `device/hwmon*/temp1_input` of the adapter [K26] | none | not measured | each 10 s: 0.4 MB | None | XS | 0686 |
| V57 | Light power, heat and voltage of an optical module (SFP) | `ETHTOOL_MSG_MODULE_EEPROM_GET` [K20] | `CAP_NET_ADMIN`: the unit has it today | 1 call each 60 s; not measured | on a change: ~0; no module: none | Serial number is in the same memory: do not read that page | S | 0686, own step |
| V49 | Highest step of the cooling devices, as a share | `/sys/class/thermal/cooling_device*` | none | not measured; many files on some hosts: each 60 s | on a change: ~0 | None | XS | 0686 |

### 3.6 Router and NAT → 0687

| # | Value | Source | Right | Load | Bytes per day | Private data; what the raw form adds | Size | Proposal |
|---|---|---|---|---|---|---|---|---|
| V50 | **Outside address as the router sees it: class and salted hash.** A private class means a second NAT. It needs no third party. The public address event exists (`lw-model/public_addr.rs:42`) | UPnP `GetExternalIPAddress` [U1] | none | 1 more request per poll | on a change: ~0 | Class and hash. Raw: the public address of the owner. Never store it | S | 0687 |
| V51 | NAT on; kind of connection; time to an idle disconnect | `GetNATRSIPStatus`, `GetConnectionTypeInfo`, `GetIdleDisconnectTime` [U1] | none | 3 requests per hour | on a change: ~0 | None | S | 0687 |
| V52 | Count of open port rules, and a change of it | `GetGenericPortMappingEntry` [U1] | none | 1 request per rule, at most 64, each hour | on a change: ~0 | A count. Raw: devices, ports and programs of the home | S | 0687 |
| V53 | IPv6 firewall on; may a program open it | `GetFirewallStatus` [U2] | none | 1 request per hour | on a change: ~0 | None | XS | 0687 |
| V54 | Restart number of the router. It grows at each restart | `BOOTID.UPNP.ORG` in the SSDP answer [U3] | none | the answer of the search of today | on a change: ~0 | A number | XS | 0687. Old routers do not send it |
| V55 | Kind of NAT: one outside port for all targets, or a new one for each | Two STUN servers from one socket [R1][R2] | none | 2 packets per hour and path | ~0 | A class. The second server is a new third party | S | later: decision D1 |

### 3.7 Clock, log, DNS of the host → 0688

| # | Value | Source | Right | Load | Bytes per day | Private data; what the raw form adds | Size | Proposal |
|---|---|---|---|---|---|---|---|---|
| V60 | Clock source of the kernel and its change | `current_clocksource`; `kernel/time/clocksource.c` can mark one as unstable [K27] | none | 1 file each 60 s | on a change: ~0 | None | XS | 0688 |
| V61 | Correction of the rate; kind of time service; distance to the source; leap second | chrony: the reply that is read today has them (`sense/host/clock.rs:23`) [C1]. systemd: D-Bus `timesync1`, `NTPMessage` and `Frequency` [C4]; the manual lists both and says "not documented". Not `adjtimex` (section 3.0) | none | free; 1 D-Bus call each 60 s | 0.1 MB | No server name: it can show the place | S | 0688, after 0667 |
| V62 | More templates: connection table full, neighbour table full, bad clock source, low voltage, PCIe error, interrupt that nobody took, stopped CPU, file system error | Journal, as today. Texts: [K1][K8][K27][K29] | the right of today | free: same reader | ~0 | Only the template, no text | S | 0688, one row in a table for each |
| V63 | The host uses encrypted DNS or DNSSEC (off, if possible, always); it uses a proxy (yes or no) | `org.freedesktop.resolve1`: `DNSOverTLS`, `DNSSEC` [C2]; proxy: NetworkManager | none; D-Bus | 2 calls each 60 s; not measured | on a change: ~0 | A class. Raw proxy: name of a server | S | DNS: 0688. Proxy: add to 0674 |
| V64 | Local resolver: questions, cache hits, failed DNSSEC checks | `TransactionStatistics`, `CacheStatistics`, `DNSSECStatistics` [C2] | none; D-Bus | 1 call each 60 s; not measured | 0.2 MB | Sums only | XS | 0688 |
| V65 | "The public resolver answers from another site". It explains a step in the DNS time | NSID option in our own question [R3], or `id.server` [R4] | none | 0 more packets with NSID; about 30 bytes more | on a change: ~0 | Salted hash. Raw: the name often holds a city | S | 0688, own step. Not checked: which resolvers answer |

### 3.8 macOS → 0689

| # | Value | Source | Right | Load | Bytes per day | Private data; what the raw form adds | Size | Proposal |
|---|---|---|---|---|---|---|---|---|
| V70 | **ARP: requests, replies, time-outs, drops, duplicate addresses.** Counts without the list that Apple hides | `net.link.ether.inet.stats`, `struct arpstat` [X1] | none (Mac: ran, not zero) | 1.6 µs (Mac) | 0.4 MB | None | S | 0689 |
| V71 | Counters of IP, UDP, ICMP, IPv6, ICMPv6, IGMP; network buffers | `net.inet.ip.stats`, `udp.stats`, `icmp.stats`, `net.inet6.*.stats`, `kern.ipc.mbstat` [X2] | none (Mac: ran, not zero) | about 10 µs for all (Mac) | ~0 for errors | None | S | 0689 |
| V72 | Multicast, dropped packets, collisions, MTU | `if_data64` of `IFDATA_GENERAL` (not `NET_RT_IFLIST2`: MF10); the drops of the send queue are in the same message | none (Mac: ran). Errors and receive drops were 0: not proved | free with M1 | 0.3 MB | None | XS | 0757: same struct |
| V73 | Count of default routes, IPv6 routers and virtual interfaces; forwarding; TCP settings | `NET_RT_DUMP2` [X3]; `net.inet.ip.forwarding`, `net.inet.tcp.*` | none (Mac: the route list ran; the settings are not checked) | 6.2 µs (Mac) | on a change: ~0 | A count | S | 0689 |
| V74 | Count of IPv4 addresses; flags and age of IPv6 addresses; renewals and options of the lease; servers left out; kind of the own MAC | `getifaddrs`; `SIOCGIFAFLAG_IN6`, `SIOCGIFALIFETIME_IN6` (`netinet6/in6_var.h`); `DHCPInfoGetOptionData` | none stated; not checked | not measured | on a change: ~0 | Counts and classes, as V6 and V7 | S | 0689 |
| V75 | **Activity of AirDrop and Sidecar on the radio.** The Mac can leave its channel for them | Counters of `awdl0` and `llw0`, from `IFDATA_GENERAL` (MF10) | none (Mac: `awdl0` is up and its counters are not 0) | free with M1 | 0.3 MB | Bytes only | XS | 0689. The effect on the delay is not checked |
| V76 | Radio on; transmit power; kind of security; mode of the interface. **The time of a roam**, of a power switch and of a country change, without a name | `powerOn`, `transmitPower`, `security`, `interfaceMode` of CWInterface; events `CWEventTypeBSSIDDidChange`, `PowerDidChange`, `CountryCodeDidChange` of `CoreWLANTypes.h` | none stated; not checked without the location right | free: notices | on a change: ~0 | A class | XS | 0689 |
| V77 | Access points in range without a name: channel, signal, beacon interval. The time of the last scan | `cachedScanResults` of CWInterface; it starts no scan. Event `ScanCacheUpdated` | none for signal and channel (PM 4.2, trap 6: ran); the rest: not checked | not measured | 0.3 MB | No name. The list of channels and signals can point to a place: guests do not get it | S | 0689. An own scan: no, it disturbs the connection |
| V78 | Load of each CPU, load average, swap, linkwatch itself (CPU, queue, memory) | `host_processor_info`, `vm.loadavg`, `vm.swapusage`, `proc_pid_rusage` | none (Mac: ran) | 12.2 µs and 2.5 µs (Mac) | 1.0 MB | None | S | 0689 |
| V79 | Low Power Mode; battery level; correction of the clock rate | `lowPowerModeEnabled`; `IOPSCopyPowerSourcesInfo`; `ntp_adjtime` | none (`ntp_adjtime` ran; the rest: header) | not measured | on a change: ~0 | A number | XS | 0689 |
| V80 | Free space; waiting time and errors of the disk | `statvfs`; `IOBlockStorageDriver` statistics (`IOBlockStorageDriver.h`) | none (Mac: keys present) | not measured | each 60 s: 0.08 MB | None | XS | 0689 |
| V81 | **Readers that need no Linux interface:** UPnP of the router, path trace, path MTU, public address, speed test, kernel time of a probe. Later also 0232, 0233 and 0234 | The present crates `lw-router`, `lw-speed`, `sense/probe` | none; the local network rule of macOS (PM 4.4) | as on Linux | as on Linux | as on Linux | M | 0689. **No task says today if the Mac runs them** |
| V82 | Cable: EEE and flow control are on | `SIOCGIFMEDIA`, flags `IFM_EEE`, `IFM_FLOW` (`net/if_media.h`) | none; not checked: no cable adapter | free with M1 | on a change: ~0 | None | XS | add to 0678 |
| V83 | Captive portal, metered connection, proxy (yes or no), encrypted DNS | `NWPath` `isExpensive`, `isConstrained`; `SCDynamicStoreCopyProxies`. Portal and encrypted DNS: no public source found yet | none stated; not checked | pushed | on a change: ~0 | A class | S | 0689 |
| V84 | Adapter, driver, kernel and firmware version, as 0662; USB adapter: speed and version | `kern.osrelease`; IOKit registry of the adapter | none stated; not checked | on a change | ~0 | No serial number | XS | 0689 |
| V85 | Error kinds of the cable adapter | `IOEthernetStats` (IOKit header) | none stated. **Not proved: the driver must fill it** (PM 4.2) | not checked | ~0 | None | XS | 0689, only after a proof on a cable |

## 4. Read by `check`, not stored

These readers look like collectors. They run only for `linkwatch check` or `calibrate`.

| Value | Code | New place |
|---|---|---|
| Reverse path filter | `check/host.rs:65` | V5 |
| Alignment errors of the cable | `check/host.rs:109` | V41 |
| Power control of the adapter, ASPM rule | `check/host.rs:138` | V47, 0686 |
| Random MAC | `check/host.rs:168` | V6 |
| MTU below 1500 | `check/host.rs:174` | 0670 |
| Default routes with one metric | `check/host.rs:211` | V3 |
| Connection table, bridges | `check/host.rs:270` | V16, V8 |
| Pressure over 10 s | `check/deep.rs:85` | stored as raw totals already |
| Which program sets the clock | `check/preflight_local.rs:35` | V61 |
| Country of the radio | `check/preflight_wifi.rs:23` | 0673, two bits |
| Router audit (SNMP, ports, TR-064) | `crates/lw-router/src/audit.rs` | 0233; it runs only on demand |

## 5. Old refusals that change

"It answers no question today", "rare" and "only some drivers" are no reasons any more (owner 2026-12-22).

| Old text | Old reason | Now |
|---|---|---|
| `rx_frame_errors` (LW F6, `ethernet-telemetry.md:75`) | Two drivers do not fill it; 0.18 MB per day | V41. A zero is not stored, so the size is ~0 |
| Airtime of the station (PM 7) | Only a few drivers | V35 |
| Notices about country rules (PM 7) | Rare, no conclusion | V37 |
| `LINKSTATE_GET` (`ethernet-telemetry.md:47`) | Drivers may omit it | V43 |
| `ethtool -S` (PM 7) | Private data; root only; other names for each driver | V45. The kernel source permits each user, and the names are no private data [K21] |
| Encrypted DNS of the host (LW C7) | Our probes do not use it | V63 |
| Echo answers with a wrong token (LW A7) | A wrong match is impossible | V18: one counter, free |
| Proxy (LW E8) | Rare at home | V63, in 0674 |

These refusals stay. Reasons: a new right, private data, or a disturbance.

- eBPF and tracepoints: strong rights, and they see the traffic of other programs.
- `drop_monitor`: the unit has the right today (`CAP_NET_ADMIN`). But a start changes one setting for the whole kernel, and the packet mode copies packets of other programs [K30]. V10 to V17 count most of these losses.
- `sock_diag` of other programs: it shows who talks to whom.
- Own ARP and DHCP requests, LLDP: `CAP_NET_RAW`, or a risk for the lease.
- The cable test: it stops the link.
- The unified log of macOS; undocumented keys and private frameworks.
- A QUIC client (LW E9) and the TLS time (LW E7): a new contact with a server. The owner decided D3 a.

## 6. What the hosts gave

### 6.1 Lab (Linux), `/proc` and `/sys`, read only, `nice -n 19`

| Group | Present | Absent or closed |
|---|---|---|
| Neighbours, routes | `arp_cache`, `ndisc_cache`, `gc_thresh3`, `route`, `ipv6_route` | networkd LLDP |
| Transport | `snmp`, `snmp6`, `netstat`, `sockstat`, `igmp`, `softnet_stat`, `nf_conntrack_count` | `nf_conntrack` table and statistics |
| CPU | `interrupts`, `softirqs`, `stat`, `schedstat`, `cpufreq`, `cpuidle`, `clocksource` | `pressure/irq`; time in `core_throttle` |
| Both adapters | `carrier_*_count`, all `statistics/*`, `device/power/*`, `msi_irqs`, `tx_timeout`, PCIe speed and width, `clkpm`, own temperature chip | `l1_aspm`; USB files (no adapter is on USB) |
| Other | Bluetooth device, cooling devices, file system errors, `diskstats` | battery, `edac`, thermal zones |

Time of one read, mean of 10: `interrupts` 378 µs, `netstat` 282, `snmp6` 108, `snmp` 96, `ipv6_route` 92, `stat` 89, `diskstats` 88, `ndisc_cache` 74, `arp_cache` 68, `softnet_stat` 63, `self/status` 55, `route` 53, `softirqs` 48, `conntrack_count` 46, `igmp` 46, `meminfo` 45, `sockstat` 43, `self/stat` 35.
A script made these reads. A Rust reader is not slower.

### 6.2 Mac

- The IPv4 neighbour list was empty. The IPv6 list had entries, but each MAC was a placeholder. xnu does this for a program without the entitlement [X3].
- `net.inet.tcp.stats` gave only zeros. The other counters of V70 and V71 were not zero.
- Trap for the next person: Apple signs its own `python3`. It sees the neighbour list. An own program does not.
- One read of a counter group takes 1.4 to 2.2 µs of CPU time.

### 6.3 Not checked

- Each netlink, ethtool, nl80211 and Bluetooth call of section 3. The lab read was limited to `/proc` and `/sys`. The right comes from the kernel source. These tasks prove them: 0682 (V1, V4), 0683 (V17), 0685 (V30 to V39), 0686 (V43 to V45, V57).
- On the Mac: the counters of `awdl0` while AirDrop runs; each CoreWLAN value of V76 and V77 without the location right; V74, V83, V84 and a part of V79; a cable adapter (V82, V85). Task 0689 proves them, and 0678 proves V82.
- Which routers answer V51 to V54, and which public resolvers answer V65.
- "No public header found": a search by name in the headers of the macOS 27 SDK. A search can miss a value with another name.
- Windows: nobody searched. The column repeats `platform-maximum.md`.

## 7. Decisions for the owner

| # | Question | Options | Recommendation and reason |
|---|---|---|---|
| D1 | V55, kind of NAT: may linkwatch ask a second STUN server? | a) no; b) yes, when the user sets two servers | **b.** It stays off by default, as the public address test. No new contact without the user |
| D2 | Name of the provider | a) no; b) the user types it; c) ask a third party | **b.** Option c gives the public address to a third party |
| D3 | Bluetooth traffic (V40b) and Bluetooth on a Mac | a) no; b) Linux only: add `AF_BLUETOOTH` to the unit; c) also the Mac, with its permission question | **a.** V40 gives the count of connections with no new right. Take b only if V40 shows that Bluetooth moves with Wi-Fi faults |
| D4 | The raw form of private values outside the home list: outside address, name of the resolver site, port rules, Bluetooth addresses | a) only class, count and salted hash; b) raw, with a warning, as in 0690 | **a.** The class answers each network question. The raw form names the owner or the place |
| D5 | V45, counters of the driver: up to 3.5 MB per day | a) each level; b) only `diagnose` and `deep` | **a**, if the measured load is small. You asked for all data, and nobody can make them later |

**Coordinator, 2026-12-22:** the recommendations stand as defaults: D1 b, D2 b, D3 a, D4 a, D5 a. The owner can change each one.

## 8. Tasks

| Task | Content | Rows | Size | After |
|---|---|---|---|---|
| [0682](../../tasks/0682-linux-neighbours-routes-counts.md) | Neighbours, routes, address facts | V1–V8 | M | 0667, 0670, 0671 |
| [0683](../../tasks/0683-linux-packet-counters.md) | Packet counters of the host | V10–V19 | M | 0677 |
| [0684](../../tasks/0684-linux-cpu-interrupts-self.md) | CPU, interrupts, linkwatch itself | V20–V28 without V27 | M | 0683 |
| [0685](../../tasks/0685-wifi-station-radio-bluetooth.md) | Station, radio, Bluetooth | V30–V40 | M | 0673 |
| [0686](../../tasks/0686-cable-bus-heat.md) | Cable, bus, heat, battery | V9, V41–V49, V56, V57 | M | 0221 E3, 0684 |
| [0687](../../tasks/0687-router-upnp-more.md) | Router and NAT over UPnP | V50–V54 | S | 0667 |
| [0688](../../tasks/0688-clock-log-host-dns.md) | Clock, log templates, DNS of the host | V60–V65 | M | 0667, 0672 |
| [0689](../../tasks/0689-macos-more-counters.md) | macOS: counters and portable readers | V70–V85 without V72, V82 | M | 0679 |

Small values for open tasks: V72 and V82 to 0757, V27 to 0662, the answers of V18 to 0668, the proxy of V63 to 0674.
**Changed by the coordinator:** 0677 waits only for 0667 (its rows B9 and B11 are in 0670 now); 0685 goes before 0673; V27 is in 0684 and 0686.
**Order:** 0667, 0683, 0684, 0685, then 0682, 0686, 0687, 0688, 0689. The first three give the base for values that a session has today.

## 9. Sources (read 2026-12-22)

| # | Source |
|---|---|
| K1 | [net/core/neighbour.c](https://github.com/torvalds/linux/blob/master/net/core/neighbour.c): statistics, "table overflow", dump without a right |
| K2 | [uapi/linux/neighbour.h](https://github.com/torvalds/linux/blob/master/include/uapi/linux/neighbour.h) |
| K3 | [net/core/fib_rules.c](https://github.com/torvalds/linux/blob/master/net/core/fib_rules.c), [net/ipv4/fib_rules.c](https://github.com/torvalds/linux/blob/master/net/ipv4/fib_rules.c) |
| K4 | [ip-sysctl](https://docs.kernel.org/networking/ip-sysctl.html) |
| K5 | [sysfs-class-net](https://github.com/torvalds/linux/blob/master/Documentation/ABI/testing/sysfs-class-net) |
| K6 | [net/ipv4/proc.c](https://github.com/torvalds/linux/blob/master/net/ipv4/proc.c) |
| K7 | [snmp_counter](https://docs.kernel.org/networking/snmp_counter.html) |
| K8 | [nf_conntrack-sysctl](https://github.com/torvalds/linux/blob/master/Documentation/networking/nf_conntrack-sysctl.rst), [nf_conntrack_core.c](https://github.com/torvalds/linux/blob/master/net/netfilter/nf_conntrack_core.c) |
| K9 | [uapi/linux/sock_diag.h](https://github.com/torvalds/linux/blob/master/include/uapi/linux/sock_diag.h), [net/core/sock.c](https://github.com/torvalds/linux/blob/master/net/core/sock.c) |
| K10 | [sysfs-class-net-statistics](https://github.com/torvalds/linux/blob/master/Documentation/ABI/testing/sysfs-class-net-statistics) |
| K11 | [net/ipv4/igmp.c](https://github.com/torvalds/linux/blob/master/net/ipv4/igmp.c) |
| K12 | [filesystems/proc.rst](https://github.com/torvalds/linux/blob/master/Documentation/filesystems/proc.rst) |
| K13 | [sysfs-bus-pci](https://github.com/torvalds/linux/blob/master/Documentation/ABI/testing/sysfs-bus-pci) |
| K14 | [cpuidle](https://docs.kernel.org/admin-guide/pm/cpuidle.html) |
| K15 | [sched-stats](https://docs.kernel.org/scheduler/sched-stats.html) |
| K16 | [iostats](https://github.com/torvalds/linux/blob/master/Documentation/admin-guide/iostats.rst) |
| K17 | [psi](https://github.com/torvalds/linux/blob/master/Documentation/accounting/psi.rst) |
| K18 | [uapi/linux/nl80211.h](https://github.com/torvalds/linux/blob/master/include/uapi/linux/nl80211.h) |
| K19 | [hci_sysfs.c](https://github.com/torvalds/linux/blob/master/net/bluetooth/hci_sysfs.c): the name of a connection is adapter and handle; [hci_sock.c](https://github.com/torvalds/linux/blob/master/net/bluetooth/hci_sock.c): the read calls have no check of a right |
| K20 | [ethtool-netlink](https://github.com/torvalds/linux/blob/master/Documentation/networking/ethtool-netlink.rst), [net/ethtool/netlink.c](https://github.com/torvalds/linux/blob/master/net/ethtool/netlink.c) |
| K21 | [net/ethtool/ioctl.c](https://github.com/torvalds/linux/blob/master/net/ethtool/ioctl.c): "Allow some commands to be done by anyone" has `ETHTOOL_GSTATS` and `ETHTOOL_GSTRINGS` |
| K22 | [drivers/pci/pci-sysfs.c](https://github.com/torvalds/linux/blob/master/drivers/pci/pci-sysfs.c), [aspm.c](https://github.com/torvalds/linux/blob/master/drivers/pci/pcie/aspm.c) |
| K23 | [power_supply_class](https://docs.kernel.org/power/power_supply_class.html) |
| K24 | [sysfs-devices-power](https://github.com/torvalds/linux/blob/master/Documentation/ABI/testing/sysfs-devices-power) |
| K25 | [sysfs-bus-usb](https://github.com/torvalds/linux/blob/master/Documentation/ABI/testing/sysfs-bus-usb) |
| K26 | [mt7921/init.c](https://github.com/torvalds/linux/blob/master/drivers/net/wireless/mediatek/mt76/mt7921/init.c): example of a radio with its own chip |
| K27 | [kernel/time/clocksource.c](https://github.com/torvalds/linux/blob/master/kernel/time/clocksource.c), [timekeeping](https://docs.kernel.org/timers/timekeeping.html) |
| K28 | [adjtimex(2)](https://man7.org/linux/man-pages/man2/adjtimex.2.html): `modes` 0 needs no right; the unit blocks it |
| K29 | [raspberrypi-hwmon.c](https://github.com/torvalds/linux/blob/master/drivers/hwmon/raspberrypi-hwmon.c), [kernel/irq/spurious.c](https://github.com/torvalds/linux/blob/master/kernel/irq/spurious.c) |
| K30 | [net/core/drop_monitor.c](https://github.com/torvalds/linux/blob/master/net/core/drop_monitor.c) |
| C1 | [chronyc](https://chrony-project.org/doc/latest/chronyc.html) |
| C2 | [org.freedesktop.resolve1](https://www.freedesktop.org/software/systemd/man/latest/org.freedesktop.resolve1.html) |
| C3 | [systemd.exec, `ProtectClock=`](https://www.freedesktop.org/software/systemd/man/latest/systemd.exec.html) |
| C4 | [org.freedesktop.timesync1](https://www.freedesktop.org/software/systemd/man/latest/org.freedesktop.timesync1.html) |
| R1 | [RFC 5780](https://www.rfc-editor.org/rfc/rfc5780) |
| R2 | [RFC 4787](https://www.rfc-editor.org/rfc/rfc4787) |
| R3 | [RFC 5001](https://www.rfc-editor.org/rfc/rfc5001) |
| R4 | [RFC 4892](https://www.rfc-editor.org/rfc/rfc4892) |
| U1 | [WANIPConnection](https://openconnectivity.org/wp-content/uploads/2015/11/UPnP-gw-WANIPConnection-v1-Service.pdf) |
| U2 | [WANIPv6FirewallControl](https://openconnectivity.org/wp-content/uploads/2015/11/UPnP-gw-WANIPv6FirewallControl-Service.pdf) |
| U3 | [UPnP Device Architecture 1.1](https://openconnectivity.org/upnp-specs/UPnP-arch-DeviceArchitecture-v1.1.pdf) |
| X1 | [bsd/netinet/in_arp.c](https://github.com/apple-oss-distributions/xnu/blob/main/bsd/netinet/in_arp.c); `struct arpstat` in the SDK header `net/if_arp.h` |
| X2 | [udp_var.h](https://github.com/apple-oss-distributions/xnu/blob/main/bsd/netinet/udp_var.h), [ip_var.h](https://github.com/apple-oss-distributions/xnu/blob/main/bsd/netinet/ip_var.h) |
| X3 | [bsd/net/rtsock.c](https://github.com/apple-oss-distributions/xnu/blob/main/bsd/net/rtsock.c) |
