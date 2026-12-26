# Platform facts: macOS and Windows sources, proved or refuted

Research of 2026-12-22 and 2026-12-23. All sources were read on these days. No product code changed.
This document checks the statements of [platform-maximum.md](platform-maximum.md) (PM), [platform-seam.md](platform-seam.md),
[platform-signals.md](platform-signals.md), [collection-inventory.md](collection-inventory.md) (INV) and
[lan-and-web-collection.md](lan-and-web-collection.md) (LW) that said "not checked", gave an estimate or had no source.
If this document and one of them differ, this document is correct for the fact. It changes no decision and no scope.

## 1. How to read the tables

| Word | Meaning |
|---|---|
| confirmed | A primary source says it. "Ran" = also seen on one Mac with macOS 27.2.1, as a normal user, with no packet sent |
| wrong | A primary source says the opposite, or the statement misses a condition that changes the result |
| unknown | No public source answers it. The test in the row answers it |

- **Limit of the macOS source:** the newest public kernel source is macOS 26.5. The kernel of macOS 27 is not public. Only "ran" is a fact for 27.
- "13" in the column "From" means: the kernel source of macOS 13.0 has it. An older version was not read, so 13 is not the true minimum.
- "None" in the column "Right" means: the source has no check of a right. For Windows it means: the page names no right.
- Tests MT1 to MT9 and WT1 to WT9 are in PM section 9. New tests are in section 4.

## 2. macOS

### 2.1 Probes

| Id | Statement and place | Result | Fact | From | Right | Source |
|---|---|---|---|---|---|---|
| MF1 | A path can bind to an interface without root (PM M2; minimum not checked) | confirmed, ran | `IP_BOUND_IF` and `IPV6_BOUND_IF` take the interface index. An unknown index gives `ENXIO`. The route lookup then stays on that interface, so the second path needs its own default route there. macOS 15 also has `SO_BINDTODEVICE` with a name | 13 | None | `netinet/in_pcb.c` `netinet/ip_icmp.c` [[x3]] |
| MF2 | ICMP works without root (PM M2; minimum not checked) | confirmed, ran | `SOCK_DGRAM` with `IPPROTO_ICMP`. A raw socket gives `EPERM`. IPv4 may send echo, time stamp and mask request, code 0 only. IPv6 may send echo and node information | 13 | None | `netinet/ip_icmp.c` `netinet6/icmp6.c` |
| MF3 | The echo code of Linux works after the bind is replaced (task 0678 names no other change) | wrong (it was an assumption) | Four differences, section 2.5. Without them each IPv4 answer is read as a loss | 13 | None | `netinet/ip_icmp.c` `netinet/raw_ip.c` |
| MF4 | An error from a router on the path, and the refusal of a probe: not checked (PM 4.1, LW A1) | confirmed by source; no run | "Unreachable", "time exceeded" and "fragmentation needed" arrive as normal messages on the ICMP socket. The sender is the router. A connected socket does not get them. Run: MT11 | 13 | None | `netinet/ip_icmp.c` `netinet/raw_ip.c` |
| MF5 | TTL of the echo answer (LW A3) | confirmed, ran | IPv4 `IP_RECVTTL`, IPv6 `IPV6_RECVHOPLIMIT` | 13 | None | `netinet/ip_icmp.c` `netinet6/icmp6.c` |
| MF6 | Path MTU: "do not fragment" works on the ICMP socket (PM 4.1) | wrong for IPv6, ran | IPv4 `IP_DONTFRAG`: yes. IPv6 `IPV6_DONTFRAG` and `IPV6_RECVPATHMTU`: `EPERM` for a program that is not root. Root gets them by source | 13 (IPv4) | IPv6: root | `netinet/ip_icmp.c` `netinet6/icmp6.c` |
| MF7 | `TCP_CONNECTION_INFO` on the own socket (PM M9; minimum not checked) | confirmed | RTT in whole ms, repeated bytes and packets, bytes out of order. `TCP_INFO` is private | 13 | None | `netinet/tcp_usrreq.c` SDK `netinet/tcp.h` |
| MF8 | Receive time stamp `SO_TIMESTAMP_MONOTONIC` (PM 4.1) | confirmed, ran | The option is accepted on the ICMP socket. No send stamp was found | 13 | None | SDK `sys/socket.h` |

### 2.2 Link, addresses, counters

| Id | Statement and place | Result | Fact | From | Right | Source |
|---|---|---|---|---|---|---|
| MF9 | Link state: `SIOCGIFMEDIA` and the kernel event socket (PM M1; minimum not checked) | confirmed; the socket ran | Events for link on, link off, detached, MTU change. No event was seen in a run: MT1 | 13 | None | SDK `net/net_kev.h`, `kern/kern_event.c` |
| MF10 | Interface counters come from `NET_RT_IFLIST2` (PM M1, INV V72, V75) | **wrong for bytes**, ran | For each program that Apple did not sign as its own, the kernel rounds the byte counters down to 1024 **and cuts them to 32 bits**. They start again at 4 GiB: about 34 s at 1 Gbit/s. `net.link.generic.ifdata` (`IFDATA_GENERAL`, `net/if_mib.h`) gives the same struct with the full 64-bit value | 13 | None | `net/rtsock.c:176` `net/if_mib.c:121` |
| MF11 | MTU, multicast, drops, collisions (INV V72) | confirmed | Fields of `if_data64`; the drops of the send queue are beside it. The driver must fill errors and collisions: MT6 | 13 | None | `net/if_mib.c:121` SDK `net/if_var.h` |
| MF12 | EEE and flow control flags (INV V82) | confirmed as a declaration | `IFM_EEE`, `IFM_FLOW`. Whether a driver sets them: MT6 | 13 | None | SDK `net/if_media.h` |
| MF13 | Route socket for address changes: not checked (LW B1–B6) | confirmed; the socket opened | `RTM_NEWADDR`, `RTM_DELADDR`, `RTM_IFINFO`, route messages. The man page says that messages are lost when buffers are full: read the full state again after an error | 13 | None | `route(4)`, SDK `net/route.h` |
| MF14 | "The kernel finds the router, or not: impossible" (INV 2.3) | **wrong** | The event socket gives `KEV_INET_ARPRTRFAILURE` after repeated ARP requests without an answer, and `KEV_INET_ARPRTRALIVE` when the router answers again. The event names the interface, no MAC. IPv4 only. A run: MT1 | 13 | None | `netinet/in_arp.c:1230` SDK `net/net_kev.h` |
| MF15 | Duplicate IPv4 address (INV V70) | confirmed | Besides the counter, the event `KEV_INET_ARPCOLLISION`. It holds addresses: drop them | 13 | None | SDK `net/net_kev.h` |
| MF16 | "TCP of the whole system is always 0 on a Mac" (task 0689, INV 2.6, PM 4.2 trap 3) | **wrong for root** | The kernel gives zeros only to a program that is not root. The code is in `tcp_input.c`, not in `tcp_usrreq.c` | 13 | root | `netinet/tcp_input.c:7773` |
| MF17 | ARP, IP, UDP counters (INV V70, V71) | confirmed | No check of a right in these readers | 26 | None | `netinet/in_arp.c:1230` |
| MF18 | Lease and DHCP options (PM M6 minimum; INV V74 not checked) | confirmed | `SCDynamicStoreCopyDHCPInfo`, `DHCPInfoGetOptionData`, start and end of the lease. A lease without end gives no end time | 10.1 | None | [[a1]] |
| MF19 | The router MAC is a placeholder. Since when: not checked (PM 4.2 trap 1) | mechanism confirmed; start **unknown** | The constant `02:00:…` is in each source from macOS 13.0 to 26.5. A closed policy (`net.link.addr`) decides who gets it. What 13 to 26 do in fact: MT7. Whether a root daemon gets the real MAC: MT5 | 13 | closed policy | `net/dlil.c:6832` |
| MF20 | "Apple must approve" the entitlement for the router MAC; its name is second-hand (PM 4.4) | **unknown** | No Apple document page has the name. Search excerpts of the Apple forum say that each developer can switch it on in Xcode 27. The forum page did not open. The effect on the *router* MAC is not stated | 27 (second-hand) | entitlement | [[f1]] |

### 2.3 Sleep, host, clock

| Id | Statement and place | Result | Fact | From | Right | Source |
|---|---|---|---|---|---|---|
| MF21 | Clocks that show a sleep (PM M3; minimum not checked) | confirmed | `CLOCK_MONOTONIC` runs in sleep, `CLOCK_UPTIME_RAW` does not. `CLOCK_MONOTONIC` is adjusted by the time service. So use `CLOCK_MONOTONIC_RAW` minus `CLOCK_UPTIME_RAW` | 10.12 | None | `clock_gettime(3)` |
| MF22 | `kern.sleeptime`, `kern.waketime` (PM M3) | confirmed | Readable without root. `kern.sleeptime` holds the last sleep that the *user* saw. A short wake in the night (dark wake) can be absent: MT2 | 26 | None | `iokit/Kernel/IOPMrootDomain.cpp:1282` |
| MF23 | `IORegisterForSystemPower` (PM M3; minimum not checked) | confirmed | The program must answer "will sleep" with `IOAllowPowerChange`; without the answer the sleep waits 30 s. "Has powered on" can come seconds after the wake | 10.0 | None | SDK `IOKit/pwr_mgt/IOPMLib.h` |
| MF24 | A boot id for `lw_clock::boot_id` (it gives "unknown" today) | confirmed | `kern.bootsessionuuid` | 13 | None | `kern/kern_sysctl.c` |
| MF25 | `host_statistics64` for the CPU (PM M5) | confirmed, with a trap | For a program that is not from Apple the kernel answers 2 to 10 new values each second, **shared by all programs**. After that it gives the old value. An unchanged value is "not fresh", not "0 % load" | 13 | None | `osfmk/kern/host.c:586` |
| MF26 | Load of each CPU (INV V78) | confirmed | `host_processor_info`: user, system, idle for each CPU. No limit of requests. "Nice" is always 0 | 26 | None | `osfmk/kern/host.c:586` `osfmk/kern/processor.c:920` |
| MF27 | `thermalState`, Low Power Mode (PM M5, INV V79) | confirmed | Four levels; yes or no | 10.10.3; 12.0 | None | SDK `NSProcessInfo.h` |
| MF28 | `ntp_adjtime` as a read (PM M10; minimum not checked) | confirmed; its truth is **unknown** | A read (`modes` = 0) needs no right. `maxerror` grows with the time since the last correction. Whether `timed` sets "not synchronized": MT3 | 13 | None | `kern/kern_ntptime.c` |
| MF29 | An adapter reset sends an IOKit notice (PM M8) | **unknown** | The notice functions need no right. MT1 answers it | – | None | SDK `IOKit/IOKitLib.h` |
| MF30 | Error kinds of the cable adapter (INV V85, PM 4.2 trap 4) | **unknown** | The struct declares them; the driver must fill it: MT6 | – | None | [[a2]] |

### 2.4 Wi-Fi, permissions, distribution

| Id | Statement and place | Result | Fact | From | Right | Source |
|---|---|---|---|---|---|---|
| MF31 | Signal, noise, rate, channel need no location (PM M4) | confirmed | The header names the location rule only for SSID, BSSID and country. **0 means error or not connected**, for signal, noise and rate | 10.7; events 10.10 | None | SDK `CoreWLAN/CWInterface.h` |
| MF32 | Radio on, transmit power, security, mode; channel and signal of cached scans (INV V76, V77: not checked) | confirmed by header | Same rule as MF31. `cachedScanResults` starts no scan. The BSSID event says that a roam occurred; whether it comes without location: task 0689 | 10.7; events 10.10 | None | SDK `CWInterface.h`, `CoreWLANTypes.h` |
| MF33 | SSID, BSSID, country for a daemon (PM 4.4) | **unknown** | The header: location services on, and the user permitted this program. Search excerpts of Apple staff answers: a daemon probably cannot get it, an agent can | – | location | SDK `CWInterface.h`, [[f2]] |
| MF34 | `linkQuality` 26, reason 11 (PM M7) | confirmed | As stated | 26.0; 11.0 | None | [[a3]] |
| MF35 | A daemon has local network access, an agent does not (PM 4.4) | confirmed | Automatic: each daemon that `launchd` starts, each program as root, a tool from Terminal or SSH with its children. Not automatic: an agent, a tool that another app starts. Second-hand (forum [[f3]]): on 15.3 a daemon that changed its user got "no route to host". MT5 | 15 | user, for an agent | [[a4]] |
| MF36 | The local network rule covers ICMP | **unknown** | The note names TCP and UDP only. In the source the ICMP send passes the same policy check. So a refusal is possible: MT12 | 15 | as MF35 | [[a4]] `netinet/raw_ip.c` |
| MF37 | "No signature needed" for the daemon (PM 4.4) | confirmed for the sources above; more for a release | A download needs Developer ID, hardened runtime and notarization for Gatekeeper. `SMAppService` daemons (13) start only after an administrator approves them. macOS 27: `launchd` does not load a property list with the quarantine attribute | 10.15; 27 | administrator to install | [[a5]] [[a6]] [[a7]] |
| MF38 | Each of M1 to M10 gives the same under `launchd` (PM 4.4, signals §11) | **unknown** | MT5, once as root and once with `UserName`. Without `ProcessType` the job gets light limits and its timers can be moved; that touches the 1 s tick | – | – | `launchd.plist(5)` |

### 2.5 What the echo code must do on macOS (MF3)

The present code is `crates/lw-sense/src/probe/icmp.rs`. Each line is one difference from Linux.

1. **IP header.** IPv4 answers arrive with the IP header. Set `IP_STRIPHDR` (ran: accepted), or skip the header. IPv6 answers have no header.
2. **Checksum and identifier.** The kernel does not write the ICMPv4 checksum and does not set the identifier. The program must. For ICMPv6 the kernel writes the checksum.
3. **Foreign answers.** Each ICMP socket gets all ICMP messages of the host that fit its addresses, also the answers to `ping` of another program. The token check stays, and a foreign message must not end the wait.
4. **Connect.** A connected socket gets messages of its peer only. So a TTL probe, a path MTU probe and the refusal of a probe (MF4) need a socket that is not connected. A hard error does not come as an error of `recv`.

## 3. Windows

No Windows computer exists. Each "confirmed" is documentation only.

| Id | Statement and place | Result | Fact | From | Right | Source |
|---|---|---|---|---|---|---|
| WF1 | W2 needs no location (PM W2) | confirmed | The page says so in words. The call fails if the interface is not connected | see WF2 | None | [[w1]] |
| WF2 | Minimum of W2: not checked | **unknown** | The pages leave the field empty (page of 2024-03). `windows-sys` 0.61.2 does not declare it. Older way: `wlan_intf_opcode_rssi` and `wlan_intf_opcode_channel_number`; they are not in the location list. WT1 | – | None | [[w1]] [[w2]] [[w3]] |
| WF3 | Unit of the rate of W2: not stated (PM trap 14) | **unknown** | No page gives it. WT1 | – | – | [[w2]] |
| WF4 | Location for SSID and BSSID "since Windows 11 24H2" (PM 5.1) | confirmed, but the page does not name 24H2 | It says "feature release in fall of 2024", first in Insider build 25976. Refused: list of networks, list of BSS, scan, **and `current_connection`**. Take the state from `interface_state` | fall 2024 | location | [[w3]] |
| WF5 | A service can get the location permission | **unknown** | The system question comes only for a program in the context of the user, outside `System32`. WT1 | fall 2024 | location | [[w3]] |
| WF6 | The disconnect reason needs a capability (PM 5.1) | confirmed; also the roam | Source MSM needs `wiFiControl`. "Roaming start" and "roaming end" exist only there | Vista | capability | [[w4]] [[w5]] |
| WF7 | W3 minimum "see the page" | confirmed | `IcmpSendEcho2Ex`: Vista SP1. `Icmp6SendEcho2`: XP | Vista SP1 | None | [[w6]] [[w7]] |
| WF8 | W3 gives whole ms (PM trap 7) | confirmed | `RoundTripTime` is "in milliseconds". A finer value needs a raw socket (administrator) or W4 | 2000 | None | [[w8]] [[w9]] |
| WF9 | The source address selects the path | confirmed by the default | Since Vista the strong host model is the default: a source address keeps the packet on its interface. If `WeakHostSend` is on, this is not true. WT10 | Vista | None | [[w6]] [[w10]] |
| WF10 | Refusal of a probe: not checked (LW A1) | confirmed | The status tells net, host, protocol and port "unreachable", TTL expired, and packet too big | 2000 | None | [[w8]] |
| WF11 | Late answer (LW A2) | confirmed | The wait time is a parameter. For IPv6 it counts only in the synchronous call; with an event the program needs its own timer | Vista SP1 | None | [[w6]] [[w7]] |
| WF12 | Bind of TCP and UDP to an interface | confirmed | `IP_UNICAST_IF` (index in network byte order), `IPV6_UNICAST_IF` (host byte order). They select the interface for sending only | Vista | None | [[w11]] [[w12]] |
| WF13 | W1: events of link and route (PM W1) | confirmed; a pulled cable is **unknown** | The callback row is not complete: read the entry again. No page promises an event for a cable: WT9 | Vista | None | [[w13]] [[w14]] |
| WF14 | `NotifyUnicastIpAddressChange`: not checked (LW B) | confirmed | As WF13, for addresses | Vista | None | [[w15]] |
| WF15 | MTU, multicast, discards, errors (INV: no document) | confirmed | `MIB_IF_ROW2`: MTU, discards and errors in both directions, unknown protocols, multicast bytes. Multicast packets are counted together with broadcast. The index is not stable: use the LUID | Vista | None | [[w16]] |
| WF16 | W4 (PM W4): Windows 10 1703 | confirmed for v0 | `TCP_INFO_v1` adds the time in which the receiver, the network or the program was the limit. It needs build 20348: **Windows 11 yes, Windows 10 no**. The page of the control code says Vista; the page of the struct is stricter | v0 1703; v1 20348 | None | [[w17]] [[w18]] |
| WF17 | TCP of the host "refused: more rights" (INV 2.6) | **wrong** | Only the statistics of *each connection* need an administrator. `GetTcpStatisticsEx2` gives segments, repeated segments, resets and failed connections of the host | 1709 | None | [[w19]] [[w20]] |
| WF18 | ICMP counters for each type (INV: no document) | confirmed | `GetIcmpStatisticsEx`: errors, and one count for each of 256 types | XP | None | [[w21]] |
| WF19 | The kernel finds the router; count of neighbours (INV: no document) | confirmed | `GetIpNetTable2`: state of each entry (for example "unreachable"), is a router, time of the last contact. No event for it was found | Vista | None | [[w22]] |
| WF20 | W5: clocks and suspend notice (PM W5) | confirmed; modern standby **unknown** | One clock leaves sleep out, the other does not. The notice has a callback, so a service without a window can use it. WT6 | 10; 7; notice 8 | None | [[w23]] [[w24]] |
| WF21 | Load of each CPU (INV: no document) | confirmed, weak | Only `NtQuerySystemInformation`; the page warns that it can change. `GetSystemTimes` is a sum, and above 64 CPUs only of one group | XP SP1 | None | [[w25]] [[w26]] |
| WF22 | Time stamps are for UDP only (PM 5.1) | confirmed | The page: "support is scoped to UDP sockets" | page of 2020-10 | setting of the system | [[w27]] |
| WF23 | A normal service account is enough (PM D4) | **unknown** | `LocalService` has minimum rights and no identity in the network. No page of W1 to W10 asks for more. WT1 proves it | – | – | [[w28]] |
| WF24 | Firewall | confirmed | Default: outgoing is allowed; incoming is blocked, unless it answers a request. So probes need no rule. The web page for other devices needs one (administrator) | – | administrator, for the rule | [[w29]] |
| WF25 | Signature | confirmed | Not needed to run. SmartScreen warns about each new file without reputation, also with an EV certificate. Smart App Control (Windows 11) blocks an unsigned file without reputation | – | None | [[w30]] |
| WF26 | A local call for "the clock is correct" (PM 5.3) | **unknown** | None found. WT7 | – | – | – |
| WF27 | Drivers fill W7; W9 shows a reset; a scan of another program gives a notice; first value of power save; `MhzLimit` falls (PM 5.1) | **unknown** | No page answers this. WT2, WT3, WT4, WT5, WT8 | – | – | PM |

## 4. New tests on real hardware

No test may switch Wi-Fi off or put the development Mac to sleep.

| Test | Do | Question |
|---|---|---|
| MT10 | Cable and Wi-Fi at the same time, each with its default route | Does each bound probe leave on its own interface? |
| MT11 | A probe to an address that a router refuses; a large packet with "do not fragment" | Does the message of the router reach the socket that is not connected? |
| MT12 | The tool as an agent, without the local network permission | Is an echo to the router refused, and with which error? |
| WT10 | Cable and Wi-Fi at the same time | Does the source address of `IcmpSendEcho2Ex` select the interface? |

MT5 needs two runs: the daemon as root, and with `UserName`. Compare the router MAC, the TCP counters and the local network access.

## 5. Effect on tasks

| Fact | Task | Effect |
|---|---|---|
| MF3, MF4 | 0678 | The echo code needs a macOS part, not only another bind |
| MF10 | 0678, 0689 | Read bytes from `IFDATA_GENERAL`. V75 also reads bytes |
| MF21 | 0678 | `lw_clock::mono_ns` reads `CLOCK_MONOTONIC`. On a Mac it runs in sleep, so the run would never see a sleep. Use `CLOCK_UPTIME_RAW` there |
| MF14 | 0678 or 0689 | One more value is possible with no new right. The scope is a decision of the coordinator |
| MF16 | 0689 | The reason "always 0" was wrong. The task text is corrected; the scope is the same |
| MF25 | 0679 | An unchanged CPU value is "not fresh" |
| WF2, WF4 | 0681 | Fallback for the signal; do not use `current_connection` |
| WF16, WF17 | 0680 | v0 is the base. Host TCP counters are possible |

**Root or not (MF6, MF16, MF38). Decided by the owner, 2026-12-23: the macOS service runs as its own user ([task 0757](../../tasks/0757-one-crate-for-system-calls-and-macos-link.md)).** PM D1 says "a LaunchDaemon". `launchd` runs it as root if `UserName` is absent.
Recommendation: **an own user with `UserName`.** The program has a web page and reads data from the network, so root is a risk.
Cost: no host TCP counters and no IPv6 path MTU; they are `permission`. Risk: the second-hand report in MF35.
If MT5 shows that `UserName` loses the local network, root is the fallback.

**`unsafe`. Decided by the owner, 2026-12-23: one small crate may use it ([task 0757](../../tasks/0757-one-crate-for-system-calls-and-macos-link.md)). The ADR is open.** the workspace forbids `unsafe` (`Cargo.toml`, `unsafe_code = "forbid"`). No platform document names this limit for macOS or Windows.
- Possible with the safe functions of `nix` 0.32 and `socket2` 0.6.5 (read, not compiled): bind by index, the echo with its IP header (the TTL is in it), `IP_DONTFRAG`, the clocks, the route socket, the addresses.
- Not possible: each `sysctl` (byte counters, boot id), `SIOCGIFMEDIA`, `TCP_CONNECTION_INFO`, IOKit, CoreWLAN, the CPU load, and each Windows function of `windows-sys`. The kernel event socket gives nothing until an `ioctl` sets its filter.

Recommendation: **one small adapter crate that may use `unsafe`**, all other crates stay as they are. It needs an ADR (task 0757). Other way: safe crates of other authors; they were not examined.

## 6. Not verified

- macOS 27: only the lines with "ran". Apple can change a rule there and the public source does not show it yet.
- The Apple forum did not open for a program. MF20, MF33 and MF35 use excerpts of a search engine: second-hand.
- INV V73, V80, V83 and V84 were not checked again. A captive portal and encrypted DNS still have no public source.
- The time cost of a read was not measured.

## 7. Sources

Kernel source: `apple-oss-distributions/xnu`, tag `xnu-12377.121.6` (macOS 26.5), compared with `xnu-8792.41.9` (macOS 13.0). The list of Apple [[x18]] joins tag and version.
A kernel file in a table is under <https://github.com/apple-oss-distributions/xnu/tree/xnu-12377.121.6/bsd>; `osfmk/` and `iokit/` are beside `bsd/`. A number after it is the line.
SDK: the headers of `MacOSX27.3.sdk`. Man pages: macOS 27.2.1.

[x3]: https://github.com/apple-oss-distributions/xnu/blob/xnu-11215.1.10/bsd/sys/socket.h
[x18]: https://github.com/apple-oss-distributions/distribution-macOS
[a1]: https://developer.apple.com/documentation/systemconfiguration/scdynamicstorecopydhcpinfo
[a2]: https://developer.apple.com/documentation/iokit/ioethernetstats
[a3]: https://developer.apple.com/documentation/network/nwpath/linkquality-swift.property
[a4]: https://developer.apple.com/documentation/technotes/tn3179-understanding-local-network-privacy
[a5]: https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution
[a6]: https://developer.apple.com/documentation/servicemanagement/smappservice
[a7]: https://developer.apple.com/documentation/macos-release-notes/macos-27-release-notes
[f1]: https://developer.apple.com/forums/thread/841958
[f2]: https://developer.apple.com/forums/thread/759044
[f3]: https://developer.apple.com/forums/thread/776552
[w1]: https://learn.microsoft.com/en-us/windows/win32/api/wlanapi/ne-wlanapi-wlan_intf_opcode
[w2]: https://learn.microsoft.com/en-us/windows/win32/api/wlanapi/ns-wlanapi-wlan_realtime_connection_quality
[w3]: https://learn.microsoft.com/en-us/windows/win32/nativewifi/wi-fi-access-location-changes
[w4]: https://learn.microsoft.com/en-us/windows/win32/api/wlanapi/nf-wlanapi-wlanregisternotification
[w5]: https://learn.microsoft.com/en-us/windows/win32/api/wlanapi/ne-wlanapi-wlan_notification_msm-r1
[w6]: https://learn.microsoft.com/en-us/windows/win32/api/icmpapi/nf-icmpapi-icmpsendecho2ex
[w7]: https://learn.microsoft.com/en-us/windows/win32/api/icmpapi/nf-icmpapi-icmp6sendecho2
[w8]: https://learn.microsoft.com/en-us/windows/win32/api/ipexport/ns-ipexport-icmp_echo_reply
[w9]: https://learn.microsoft.com/en-us/windows/win32/winsock/tcp-ip-raw-sockets-2
[w10]: https://learn.microsoft.com/en-us/windows/win32/api/netioapi/ns-netioapi-mib_ipinterface_row
[w11]: https://learn.microsoft.com/en-us/windows/win32/winsock/ipproto-ip-socket-options
[w12]: https://learn.microsoft.com/en-us/windows/win32/winsock/ipproto-ipv6-socket-options
[w13]: https://learn.microsoft.com/en-us/windows/win32/api/netioapi/nf-netioapi-notifyipinterfacechange
[w14]: https://learn.microsoft.com/en-us/windows/win32/api/netioapi/nf-netioapi-notifyroutechange2
[w15]: https://learn.microsoft.com/en-us/windows/win32/api/netioapi/nf-netioapi-notifyunicastipaddresschange
[w16]: https://learn.microsoft.com/en-us/windows/win32/api/netioapi/ns-netioapi-mib_if_row2
[w17]: https://learn.microsoft.com/en-us/windows/win32/api/mstcpip/ns-mstcpip-tcp_info_v0
[w18]: https://learn.microsoft.com/en-us/windows/win32/api/mstcpip/ns-mstcpip-tcp_info_v1
[w19]: https://learn.microsoft.com/en-us/windows/win32/api/iphlpapi/nf-iphlpapi-gettcpstatisticsex2
[w20]: https://learn.microsoft.com/en-us/windows/win32/api/iphlpapi/nf-iphlpapi-setpertcpconnectionestats
[w21]: https://learn.microsoft.com/en-us/windows/win32/api/iphlpapi/nf-iphlpapi-geticmpstatisticsex
[w22]: https://learn.microsoft.com/en-us/windows/win32/api/netioapi/ns-netioapi-mib_ipnet_row2
[w23]: https://learn.microsoft.com/en-us/windows/win32/api/realtimeapiset/nf-realtimeapiset-queryunbiasedinterrupttime
[w24]: https://learn.microsoft.com/en-us/windows/win32/api/powerbase/nf-powerbase-powerregistersuspendresumenotification
[w25]: https://learn.microsoft.com/en-us/windows/win32/api/winternl/nf-winternl-ntquerysysteminformation
[w26]: https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getsystemtimes
[w27]: https://learn.microsoft.com/en-us/windows/win32/winsock/winsock-timestamping
[w28]: https://learn.microsoft.com/en-us/windows/win32/services/localservice-account
[w29]: https://learn.microsoft.com/en-us/windows/security/operating-system-security/network-security/windows-firewall/
[w30]: https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation
