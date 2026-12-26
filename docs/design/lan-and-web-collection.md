# What linkwatch must still collect: home network and web services (spec for tasks 0230 and 0231)

Status: accepted by the owner, 2026-12-22: D1 to D4 option a. Docs only. Base: 0021dad4.
State of 2026-12-26: steps 0667, 0668 and 0677 are built; 0669 to 0675 are open. The column "Today" and section 8 show the state of 2026-12-22.
Tasks: [0230](../../tasks/0230-n12-lan-health-dhcp-timing-address-conflict-rogue-ra-dns-hijack.md), [0231](../../tasks/0231-n13-http-timing-and-captive-portal.md), and the steps 0667 to 0675 (section 8).
The full list of values, also those without a question: [collection-inventory.md](collection-inventory.md). Its section 5 changes the proposals of the rows A7, C7, E8 and F6.
Marks: [S1]..[S16] are web sources (section 10), all read on 2026-12-22. "Kernel" is the Linux source, read on the same day.
"Estimate" is a calculated value, not a measurement. "Not checked" means that nobody looked.
Code paths start in `crates/`. `sense/` is `crates/lw-sense/src/`, `run/` is `crates/lw-run/src/`.
Dropped task ids in this file: 0230 is now 0670 to 0674 (proof: 0755); 0231 is now 0674 and 0675 (proof: 0755); 0653 is now 0685 and 0686; 0232 is dropped (the owner postponed the upload test).

**The main result.** The greatest loss is not a missing new probe. It is the detail of the probes that run today.
When a router answers "no route", the session stores `timeout`. When an answer comes after 900 ms, the session stores `timeout`.
When one of three targets fails, the session does not say which one. These data cost no new packet.
A second result: no public web server was found whose terms allow an HTTP check by another program. So the HTTP probe stays off by default.

**This spec says what to collect.** It has no findings, no limits for a verdict and no report texts.

## 1. Rules for each new datum

1. **Three states.** *Value*: the record has it. *Missing*: the reader ran, and the source has no value. *Not read*: no reader ran, or it failed.
   A session must keep the three states apart. The event `reader_state` (section 1.1) does this.
2. **Optional.** Each new field is an `Option` with `#[serde(default)]`. A new event kind reads as `Unknown` in an old program (`lw-model/src/model.rs:370`). `v` stays 1.
3. **The stored result of today does not change.** `ok`, `rtt_ms`, `err` and the path state keep their values. New detail goes into new fields.
4. **No new third party** without a decision of the owner (section 9).
5. **No private data.** A new field holds a class, a role, a count, a time or a salted hash. It never holds an address, a URL, a name or a page.
6. **The evidence bundle is an allow-list.** An event kind with no rule keeps only its time and type (`lw-store/src/evidence/redact.rs:247`, `:296`).
   Each task adds one rule and one test for its event. The guest view gets a test too.
7. **New config keys stay outside `[targets]` and `[intervals]`.** A new key in `[targets]` ends the running session (`run/session_choice.rs:18`).
   An older program refuses a new key (`deny_unknown_fields`). The downgrade note must say so.
8. **No probe in the tick.** A new active test runs in its own task, on its own socket, bound to its path. It never delays a tick.

### 1.1 The event `reader_state`

Today a failed reader often writes only a log line (rows A8 to A12). Then "no value" and "not read" look the same.

```text
{"kind":"reader_state","reader":"router_upnp","iface":null,"state":"failed","why":"no_answer"}
state: on | off (config) | not_here (no such device or platform) | failed | other
why:   permission | no_answer | unreadable | not_built | no_source | other
```

- When: at the start of each run for each new reader, and at each change of state. `failed` starts at the third failed read in sequence.
- Bound: 1 event per reader, path and 10 min. The next event has `changes`, the count of changes in between.
- **An old session has no such event. The reader state is then "not read", never "on".**
- Why not only the `Signal` list: a Linux session writes no list, and "no list" means "all signals given" (`docs/design/platform-signals.md` 3.3).
  A new name there would say that an old session has the new datum. A `Signal` name comes only with the first rule that reads the datum.
  That task then writes the entry of `quality::entry` (`docs/design/measurer-quality.md` 5.1).

## 2. Part 1: the gap table

Proposal: **now**, later or never. Effort: XS to M. "None" for permission means: the unit of today is enough. "L" is Linux.
macOS and Windows: `not_built` for each row, if the row does not say more. "Free" means no new packet and no new process.
Each "today" cell was read in the code at the base commit.

### 2.1 Group A: the answers of our own probes

| # | Datum | Today | Why nobody can make it later | Source | Permission; load | Private data | Platform; effort | Proposal |
|---|---|---|---|---|---|---|---|---|
| A1 | **Who refused a probe**: role of the sender, ICMP type and code | `ping` sets no `IP_RECVERR` (`sense/probe/icmp.rs:43-84`). The kernel then drops "net unreachable", "host unreachable" and "time exceeded" (kernel `ping_err`). The session stores `timeout`. The IPv6 echo has the same form (`icmp6.rs`) | The message exists once | `IP_RECVERR` and the error queue, as `sense/probe/icmp/errqueue.rs` does for the trace | None; free. About 60 bytes per failed probe | Role only, no address | L; S | **now**, 0668 |
| A2 | **An answer after the time limit** (late, not lost) | The socket closes at 900 ms (`icmp.rs:81`; `icmp6.rs` too) | The packet is gone | Keep the socket 3 s more | None; free. At most 64 open sockets | None | L, macOS, Windows; S | **now**, 0668 |
| A3 | TTL of the echo answer | Not read: only the RTT leaves `ping` (`icmp.rs:74-78`) | The header is gone. A step shows another route or another device behind one address | `IP_RECVTTL` | None; free. Stored only on a change | A number | L, macOS; XS | **now**, 0668 |
| A4 | **Which target failed, and with which code** | `multi()` keeps `ok`, `of` and the median (`run/tick.rs:384-387`) | The results are merged in memory | The results of the tick | None; free. About 60 bytes per tick with a failure | Index in the target list; the list is in `meta.json` | All; S | **now**, 0669 |
| A5 | The RTT of each target | Only the median (same place) | A slow target hides behind two fast ones | As A4 | None; free. 5 MB per path and day (section 9, D4) | None | All; XS | **now**, 0669, decision D4 |
| A6 | A TCP target that refused | Accepted and refused are both `ok` (`sense/probe/tcp.rs:23-24`) | One bit is dropped. A home router or a filter can send the refusal | The connect result | None; free | None | All; XS | **now**, 0669 |
| A7 | A foreign or second echo answer | Ignored with no count (`icmp.rs:74-79`) | – | A counter | None; free | None | L; XS | later: the token makes a wrong match impossible |
| A8 | The result of a search for the ISP hop: silent, second NAT, no answer | Only log lines (`sense/probe/mod.rs:210-227`). A failed search changes nothing (`run/background.rs:212-236`) | The state of the line at that time | The result of the search | None; free. At most 1 event per 10 min | Class and two RTT values | L; S | **now**, 0669 |
| A9 | "The STUN server did not answer" | Only a debug line (`run/public_addr_task.rs:188-192`) | It looks like "not asked" | `reader_state` | None; free | None | All; XS | **now**, 0667 |
| A10 | "The router did not answer the UPnP poll" | One log line for each run of failures (`run/observer.rs:92-99`) | A dead router and a poll that is off look the same | `reader_state` | None; free | None | All; XS | **now**, 0667 |
| A11 | "The Wi-Fi read failed" | Only logged (`run/wifi_tasks.rs:201`, `:258`) | A gap in the values has no reason | `reader_state` | None; free | None | L; XS | **now**, 0667 |
| A12 | DNS servers that linkwatch leaves out (IPv6, or a port other than 53) | A log line (`sense/resolvers.rs:32-38`) or nothing (`:96-108`) | The host uses a server that the session does not name | Two counts in `reader_state` | None; free | Counts only | L; XS | **now**, 0667 |

### 2.2 Group B: link, address and lease

| # | Datum | Today | Why nobody can make it later | Source | Permission; load | Private data | Platform; effort | Proposal |
|---|---|---|---|---|---|---|---|---|
| B1 | **A failed duplicate check of an IPv6 address** | A failed automatic address is deleted. The tracker gives no event, because it never saw the address as added (`sense/rtnl_events/tracker.rs:153-168`). `ipv6_dad_failed` sees only an address that stays (`sense/link/ipv6.rs:37-48`) | The kernel sends one message | Flags of `RTM_NEWADDR` and `RTM_DELADDR`, dropped at `sense/rtnl_events/parse.rs:105-110` | None; free | Scope and origin; no address | L; S | **now**, 0670 |
| B2 | Scope and origin of an IPv6 address (automatic, temporary, manual; link-local) | Only `family`. Link-local is dropped (`tracker.rs:79-85`) | The address can change each day | As B1 | None; free | Class only | L; XS | **now**, 0670 |
| B3 | Age of the addresses at the start of the run | The events of the first snapshot are dropped (`tracker.rs:55-60`) | The host was up before linkwatch | `IFA_CACHEINFO.cstamp` (kernel: 1/100 s since the start of the host) | None; free | A duration | L; XS | **now**, 0670 |
| B4 | MTU of the interface | Only `check` reads it (`lw-check/src/host.rs:174`). `IFLA_MTU` is not read (`parse.rs:98-104`) | A VPN or a driver can change it | `RTM_NEWLINK` | None; free | A number | L; XS | **now**, 0670 |
| B5 | Renewals of the DHCP lease | A renewal with the same server gives no event (`sense/lease/watch.rs:145-150`) | A lease file keeps only the last one | The lease file that is read today | None; free. At most 6 events per hour | A duration | L; S | **now**, 0670 |
| B6 | Lease options: MTU, and "the lease names another router than the route" | The option gives only a role for the DNS server (`sense/lease.rs`, `lease/watch.rs`) | As B5 | As B5 | None; free | A number and one bit | L; XS | **now**, 0670 |
| B7 | **IPv6 routers on the link**, two or more | One gateway: the lowest metric (`sense/link/ipv6.rs:54-69`). Two routers with one metric overwrite each other (`tracker.rs`, `route()`) | A router that leaves takes its data with it | A route dump, section 3.3 | None; 1 local request per 60 s | Salted hash | L; M | **now**, 0671 |
| B8 | Protocol, preference and lifetime of a route | Dropped (`parse.rs:112-124`) | As B7 | As B7 | None; free with B7 | Numbers | L; with B7 | **now**, 0671 |
| B9 | Options of a router advertisement (DNS servers, captive portal, NAT64 prefix) | Group 20 is not joined (`sense/rtnl_events/socket.rs:15-16`) | The message exists once | `RTNLGRP_ND_USEROPT` | None; free | Counts only | L; S | **now**, 0670: counts only; silent on most desktops (section 3.3) |
| B10 | A duplicate IPv4 address, by an own test | NetworkManager gives code 64, and it is stored | – | ARP needs `AF_PACKET` | **`CAP_NET_RAW`**; small | MAC of a neighbour | L; M | never: a new permission for a rare fault |
| B11 | More IPv4 addresses of one interface | Only the first or the one of the gateway (`sense/link.rs:141-148`) | – | `getifaddrs` | None; free | A count | All; XS | **now**, 0670: a count only |
| B12 | The reply time of the DHCP server itself | Not read | – | An own DHCP request | A port below 1024; it can disturb the lease | A host id | L; M | never: section 3.1 gives the time that a user feels |

### 2.3 Group C: DNS answers

| # | Datum | Today | Why nobody can make it later | Source | Permission; load | Private data | Platform; effort | Proposal |
|---|---|---|---|---|---|---|---|---|
| C1 | **What a DNS answer held**: count, class of address, TTL, flags | The addresses go only to `check_dns` (`run/tick.rs:373-376`). The TTL and other records are skipped (`sense/probe/dns.rs:93-101`). The flags are not read (`:193-211`) | An answer exists once | The answer that is parsed today | None; free. At most 1 event per 10 min and server class | Class and salted hash | All; S | **now**, 0672 |
| C2 | **A server that invents an address for a name that cannot exist** | Not asked | The provider can change it each day | Section 3.4, test R | None; 144 queries per day, path and server | A random name | All; S | **now**, 0672, decision D2 |
| C3 | **A box that answers DNS for each address** (interception) | Not asked | As C2 | Section 3.4, test N | None; 24 packets per day and path | A random name | All; S | **now**, 0672, decision D2 |
| C4 | A DNS answer that does not match the question | Ignored with no count (`dns.rs:64`) | The packet is gone | A counter | None; free | A count | All; XS | **now**, 0672 |
| C5 | A lost query to a gateway that is not yet known as a DNS server | Not recorded, on purpose (`run/tick/dns_slot.rs:60-62`) | – | – | – | – | All; XS | never: it must not look like a DNS fault |
| C6 | Which resolver the outside world sees | Not asked | As C2 | A "who am I" name | None; small | **A new third party** sees the resolver | All; S | later: owner decision, no server is proposed |
| C7 | DNS over TLS or HTTPS of the host | Not read | The setting can change | resolved over D-Bus | None; small | A class | L; S | later: our probes do not use it |

### 2.4 Group D: Wi-Fi

| # | Datum | Today | Why nobody can make it later | Source | Permission; load | Private data | Platform; effort | Proposal |
|---|---|---|---|---|---|---|---|---|
| D1 | **A connection attempt that failed**, with the IEEE status code | Dropped (`sense/wifi/mlme.rs:97-101`) | The kernel sends one message | `CMD_CONNECT` with a status; `CMD_AUTHENTICATE` and `CMD_ASSOCIATE` (dropped at `:89-90`) | None; free. At most 60 events, then a count | "Same access point: yes or no" | L; S | **now**, 0673 |
| D2 | An association after a poll that saw "not connected" | No event when the station state is unknown (`sense/wifi/station.rs:44-45`) | The poll sees only the end | As D1 | None; free | As D1 | L; XS | **now**, 0673 |
| D3 | A channel switch: new width, and the start notice | Only the frequency (`mlme.rs:84-87`) | One message | The same message, and `CH_SWITCH_STARTED` | None; free | Numbers | L; XS | **now**, 0673 |
| D4 | Radio rules: "world" domain, and "the access point names another country" | Only `check` reads the country (`sense/wifi/mod.rs:108`) | It explains missing channels and low power | nl80211, and the country element of the scan | None; free. On a change | **The country is private: store two bits** | L; S | **now**, 0673 |
| D5 | Beacon interval, DTIM, 802.11k/v/r, second channel, Wi-Fi 7 width of an access point | Not in `ParsedIes` (`sense/wifi/ies.rs:7-19`) | The access point can change | The scan that runs today | None; free. About 70 bytes per access point and scan | Numbers | L; S | **now**, 0673 |
| D6 | Centre frequency and transmit power of the own link | Not read (`sense/wifi/mod.rs:255-262`) | It can change with the channel | `CMD_GET_INTERFACE`, which is read today | None; free. On a change | Numbers | L; XS | **now**, 0673 |
| D7 | Association codes and roam time of wpa_supplicant | Only `DisconnectReason` (`sense/managers/parse.rs:81-88`) | One signal | D-Bus `AssocStatusCode`, `AuthStatusCode`, `RoamTime` [S16] | None; free | Numbers | L; XS | **now**, 0677 |

### 2.5 Group E: web

| # | Datum | Today | Why nobody can make it later | Source | Permission; load | Private data | Platform; effort | Proposal |
|---|---|---|---|---|---|---|---|---|
| E1 | **"The host sees a captive portal"** and "no internet", for each path | The manager reader takes only the device state (`sense/managers/parse.rs:45-70`) | The state is gone after the login | D-Bus `Connectivity` [S1], section 4.2 | None; free: NetworkManager does the check | A class | L; S | **now**, 0674 |
| E2 | The captive-portal option of the network | Not parsed (`sense/lease.rs`) | The lease changes | networkd state file, lease file [S3] | None; free | "Present", never the URL | L; S | **now**, 0674 |
| E3 | "This connection is metered" | No code reads it | The user can change it | D-Bus `Metered` [S2] | None; free | A class | L; XS | **now**, 0674 |
| E4 | **Stages of our speed test**: DNS, connect, first byte, status, redirects, IP family | Dropped (`lw-speed/src/lib.rs:134-174`) | One transfer | The test of today | None; free. 4 times per day | Numbers | All; S | **now**, 0674 |
| E5 | The error of the first speed URL when the second one works | Only a debug line (`lw-speed/src/lib.rs:57-65`) | As E4 | As E4 | None; free | Index and code | All; XS | **now**, 0674 |
| E6 | **A small HTTP request for each path**: stages and class | There is no such probe | The page works again later | Section 4.3 | None; 288 per day and path | Section 4.3 | All; M | **now**, 0675, **off by default**, decision D1 |
| E7 | Time of a TLS handshake | There is no such probe | As E6 | A TLS client | None; about 5 KB each (estimate) | The server name is readable on the line | All; M | later, decision D3 |
| E8 | A proxy that the host uses for web pages | Not read | The setting can change | NetworkManager, environment | None; free | "Yes" or "no" | L; S | later: rare at home |
| E9 | Does QUIC (UDP 443) work | Not asked | As E6 | A QUIC client | None; small | As E7 | All; M | later: a new library and a new server duty |

### 2.6 Group F: router and host values that are read and dropped

| # | Datum | Today | Why nobody can make it later | Source | Permission; load | Private data | Platform; effort | Proposal |
|---|---|---|---|---|---|---|---|---|
| F1 | A counter reset of the router, and its raw totals | Only rates are stored; a reset gives nothing (`lw-router/src/lib.rs:128-141`) | `uptime_s` shows a new connection, not a cleared counter. The volume of a day needs the totals | The poll of today | None; free. 40 bytes per poll, 0.2 MB per day | Volume of the home: **not for guests or the support pack** | All; XS | **now**, 0667 |
| F2 | Offset and largest error of the clock | Calculated, then only `synced` is stored (`sense/host/clock.rs:71-88`) | Two sessions need it to share one time line | chrony, as today | None; free. 30 bytes per host sample | Numbers | L with chrony; XS | **now**, 0667 |
| F3 | Packets that waited because the CPU had no time (`time_squeeze`) | Only `dropped` is read (`sense/run_counters/host.rs:8`) | A counter without a time | The file of today | None; free | A number | L; XS | **now**, 0677 |
| F4 | IPv6 error counters of the host | `/proc/net/snmp6` is not read (`run_counters/host.rs:33-35`) | As F3 | That file | None; free | Numbers | L; XS | **now**, 0677 |
| F5 | Share of the time in which all programs waited (PSI `full`) | Only `some` (`run_counters/host.rs:35`) | As F3 | The file of today | None; free | A number | L; XS | **now**, 0677 |
| F6 | `rx_frame_errors` | Read, not stored | – | – | – | – | L | never: decided in `ethernet-telemetry.md:75` |
| F7 | RTT of each device in the home | Dropped (`sense/lan.rs:63-67`) | – | – | – | **Shows who is at home** | L | **now, after a yes for each network**, [home-devices.md](home-devices.md), task 0690 |

### 2.7 Not a gap: a session has it, or an open task has it

| Datum | Where |
|---|---|
| Time from the link to the address, route and gateway | `rtnl` events, in ms (`lw-model/src/model/rtnl_event.rs:12-36`) |
| Duplicate IPv4 address | NetworkManager `StateChanged` with reason 64 (event of `lw-model/src/manager_event.rs`). Hosts without NetworkManager: unknown |
| Phases of a connection (`need_auth`, `ip_config`) | the same event |
| Start, length and renewal times of a lease; change of the server | event `dhcp_lease` |
| NXDOMAIN, no answer, refused | `Sample.dns_answer` |
| A speed test that got a page | `SpeedResult.err`: `html_page`, `redirect_to_local`, `http_<n>` |
| Path MTU at each level | 0643 |
| Host delay of a probe; `TCP_INFO`; queues | 0641; 0642; 0651 |
| Radio notices; second signal value; USB power; pause frames | 0649; 0653 |
| Transmit watchdog; link speeds, EEE; "not read" for traffic | 0650; 0221 E3; 0628 |
| Adapter, driver, kernel | 0662 |
| Upload; access line; router adapters | 0232; 0234; 0233 |

## 3. Part 2: the home network (0230)

### 3.1 Time to an address

No new probe. `link_up`, `self_addr_added`, `default_route_set` and `gateway_reachable` are stored with their times.
The difference is the time that a user waits. Three things are missing: B3 (the time before linkwatch started), B2 (link-local first, then global) and B5 (renewals).

- Kernel: for IPv6, the message "address added" comes at the **end** of the duplicate check. So the time includes that check.
- Not possible: which part of an IPv4 wait is the DHCP server. The log facts name a DHCP failure at level `diagnose`.

Format, all optional fields of the `rtnl` event: `scope` (`global`, `local`, `link`), `origin` (`auto`, `temporary`, `manual`, `other`), `age_s`, `mtu`.
New changes: `addr_present` and `mtu_present` (start of the run), `mtu_changed`, `dad_failed`. An old program reads them as `other` (`rtnl_event.rs:34`).
New event `lease_renewed`: `iface`, `lease_s`, `since_last_s`, `count`. At most 1 per 10 min; `count` holds the rest.

### 3.2 Duplicate address on IPv6

Kernel `addrconf.c`: a manual address stays, with the flag "failed". An automatic address is deleted, and the delete message has the flag.

1. `RTM_NEWADDR` with `IFA_F_DADFAILED` gives `dad_failed`. Today it gives a wrong `self_addr_added`.
2. `RTM_DELADDR` with the flag gives `dad_failed`, also for an address that the tracker does not know.
3. `ipv6_dad_failed` in `LinkState` does not change.

When: at each message. The bound of the listener is enough (`crates/lw-sense/src/budget.rs`). The address is not stored.

### 3.3 IPv6 routers on the link

**Main source:** a dump of the IPv6 default routes (`RTM_GETROUTE`) at the start, at each IPv6 route message and each 60 s.
A dump must also read `RTA_MULTIPATH`: two routers with one metric can be one route with two next hops.

```text
{"kind":"routers6","iface":"eth0","by":"kernel","more":0,"routers":[
  {"id":"<16 hex>","proto":"ra","metric":1024,"pref":"medium","expires_s":1800,"used":true}]}
```

- `id`: the first 16 hex digits of SHA-256(salt of the session, address), as the public address of a path is stored (`lw-model/src/public_addr.rs`). A link-local address can contain a MAC, so it is never stored.
- `proto`: `ra`, `static`, `dhcp`, `other`. `by`: `kernel` or `user_space`, from `/proc/sys/net/ipv6/conf/<if>/accept_ra`.
- When: the first dump, and each change of the set (`id`, `proto`, `metric`, `pref`). `expires_s` alone gives no event. At most 8 routers, then `more`.
- An empty list is a value: "no IPv6 router". A failed dump is `reader_state` `failed`.
- A router that sends lifetime 0 gives no default route. So a second mesh node of that kind does not appear.

**Trap: the option group is silent on most desktops.** The kernel sends `RTNLGRP_ND_USEROPT` only when it handles the advertisements itself.
NetworkManager and systemd-networkd write `accept_ra = 0` and read them in their own code. So B9 gives only a count, and an empty group proves nothing.

### 3.4 Rewritten DNS answers

| Part | What | When |
|---|---|---|
| Event `dns_answer` (C1) | For the name of today: server class, count of A records, class of the addresses, salted hash of the sorted set, smallest TTL, count of other records, flags `ra` and `aa` | First answer; then a new set, address class or flag. 1 per 10 min and server class; `changes` holds the rest |
| Test R (C2) | One A query for `<12 random hex>.invalid` to each IPv4 server that linkwatch asks today | each 600 s, for each path |
| Test N (C3) | The same query to `192.0.2.1`, where no server can be | each 3600 s, for each path |

```text
{"kind":"dns_test","iface":"wlo1","test":"reserved_name","class":"provider","answer":"address",
 "addr_class":"public","rtt_ms":12.1,"runs":6,"foreign":0}
answer: nxdomain | address | no_data | servfail | refused | no_answer | not_sent | other
```

- Stored: the first result, each change, and one line per hour with `runs`. `foreign` is C4.
- **R:** RFC 6761 says that users "MAY assume" that queries for these names "will always return NXDOMAIN responses" [S4]. So an address is proof.
  A clean answer is no proof: a server can treat `.invalid` in a special way.
  The same section says that the name resolver of a program "SHOULD NOT send queries" for such names to a DNS server. This test does it on purpose:
  it must see what the server does. A good server answers by itself, so the root servers get no load.
- **N:** RFC 5737 says that these addresses "SHOULD NOT appear on the public Internet" [S5]. So a DNS answer proves an interception.
  No answer proves nothing. Nobody ran this test yet. A router that is its own network filter also answers; the role "router or provider" stays open.
- The servers learn a random name and nothing more. No new party gets a packet. The router or provider drops the packet of N.
- Both tests wait while a speed test runs (`run/speedtest_flag.rs:27`), and 5 s after a regular DNS probe. In the profile `light` they run at half the rate.
- A name server of a company can log `.invalid` names. The key `[dns_tests] enabled = false` stops both.

## 4. Part 3: web services (0231)

### 4.1 Which servers

Each request had a generic User-Agent, from one network, one time. "No permission" means: no page was found that allows other programs.

| Server | Answer seen | `robots.txt` | Terms |
|---|---|---|---|
| Google `connectivitycheck.gstatic.com/generate_204` | 204 | 404 on this host. `www.gstatic.com`: a list of `Allow`, then `Disallow: /` [S6] | Forbidden: "using automated means to access content from any of our services in violation of the machine-readable instructions" [S7] |
| Apple `captive.apple.com` | 200, `Success` | no file: the same page | For Apple systems: "Internet connectivity validation for networks that use captive portals" [S8]. No permission |
| Microsoft `www.msftconnecttest.com/connecttest.txt` | 200 | 404 | "for your personal and non-commercial use" [S9]. No permission for this host found |
| Mozilla `detectportal.firefox.com/success.txt` | 200, `success` | 404 | "You also may not sell, resell, or duplicate any Mozilla product or service without written permission" [S10]. No permission |
| Cloudflare `cp.cloudflare.com/generate_204` | 204 | empty | "Except as expressly authorized by Cloudflare you may not make use of the Materials" [S11]. No permission |
| `1.1.1.1`, port 80 (its port 443 is a TCP target today) | 301 to HTTPS | only comments, no rule | As Cloudflare. It is not documented as a check |
| GNOME `nmcheck.gnome.org` | 200, `NetworkManager is online` | 403 | unknown |
| Ubuntu `connectivity-check.ubuntu.com` | 204 | empty | unknown: the terms do not name it |
| Debian `network-test.debian.org/nm` | 200 | 404 | Text of the package: "merely contacting the Debian connectivity check servers reveals that the user is running a Debian(-based) operating system" [S12] |
| Fedora `fedoraproject.org/static/hotspot.txt` | 200, `OK` | 302 to HTTPS | unknown |
| Arch `ping.archlinux.org/nm-check.txt` | 200 | not read | unknown |

**Result.** No server can be a default. Cloudflare's own client uses the addresses of Microsoft, Apple and Google [S13]: this is a precedent, not a permission.
Two choices need no new party for this host:

1. **The user's own URL.** Only the user and that server know.
2. **`system`: the check URL of this host.** NetworkManager gives it as `ConnectivityCheckUri`. The host already contacts this server, usually each 300 s.
   The server learns one thing more: a second program, `linkwatch/<version>`, runs at this address. Its terms are unknown. So the user must select it.

### 4.2 Signs that need no contact (on by default)

| Sign | Source | Stored in |
|---|---|---|
| Connectivity of the device, IPv4 and IPv6 | `Ip4Connectivity`, `Ip6Connectivity` [S2]: 0 unknown, 1 none, 2 portal, 3 limited, 4 full [S1] | event `web_state`: `v4`, `v6` |
| Does the host check at all | `ConnectivityCheckEnabled`, and a URI that is not empty | `web_state.check`: `on`, `off`, `unknown` |
| Metered | `Metered` [S2]: yes, no, guess yes, guess no, unknown | `web_state.metered` |
| Captive-portal option (RFC 8910 [S14]) | networkd writes `CAPTIVE_PORTAL=` to its link state [S15]. NetworkManager does not ask for option 114 (its source) | `web_state.portal_option`: `present`, `unrestricted`, `absent` |

- When: at the start and at each change. At most 1 event per path and 10 s; `changes` holds the rest.
- **`check: off` makes `v4` and `v6` "not read".** NetworkManager then guesses 3 or 4 from the default route, without a test (its source). The event must keep both values apart.
- `absent` with NetworkManager is "not read", because it does not ask. The task writes `reader_state` `not_here` for this source.
- The portal URL is never stored. The API of RFC 8908 is not asked: it is a new contact.

The speed test gets optional fields: `dns_ms`, `connect_ms`, `first_byte_ms`, `status`, `redirects`, `family` (`v4`, `v6`), `before` (list of index and error of each URL that failed first).
`dns_ms` comes from the resolver of the system and is not bound to the path (`lw-speed/src/lib.rs:134`). The field text must say so.

### 4.3 The HTTP probe (off by default)

| Point | Decision |
|---|---|
| Config | `[http_probe] urls = []` (off), `paths = []`, `interval_s = 300` (smallest 60). A value of `urls` is `http://…` or `system`. At most 3 |
| Consent | The user writes a URL, or `system`, **and** the paths. Both lists empty means off. No update changes this. The text in the example config names what the server learns |
| Expected answer | 204; or 200 with the header `X-NetworkManager-Status: online`; or 200 with the body `NetworkManager is online`; or 200 with the text of `[http_probe] expect` |
| Request | `GET`, `Host`, `User-Agent: linkwatch/<version>`, `Connection: close`. No cookie, no referrer, no query text |
| Limits | 10 s in total, 3 s for the connection, 16 KiB of the answer. No redirect is followed |
| Path | Socket bound to the path. The name is resolved once per probe, by the DNS server of that path |
| Load | About 1 KB per request (estimate): 0.3 MB per day and path. The byte limit gives at most 5.3 MB |
| Slow line | 1 KB each 300 s. A probe that takes 10 s ends as `timeout`. The next one waits for the full interval |
| Metered line | `metered` yes or guess yes: no probe, also when the path is in the list. Unknown: the path list decides |

**When it waits** (as `upload-test.md` 3.2): a speed test runs or ended less than 60 s before; a Wi-Fi scan runs; the path is not on the network of the session (`run/target_watch.rs:62`).
It does **not** wait for the end of an incident: a portal is most interesting then. It starts half a tick after a tick start and is not part of the tick.
In the profile `light` it runs each 900 s.

```text
{"kind":"http_probe","iface":"wlo1","url":0,"class":"redirect","status":302,
 "dns_ms":8.1,"connect_ms":14.0,"first_byte_ms":31.5,"total_ms":31.9,"bytes":412}
class: ok | redirect | other_body | http_error | dns_failed | connect_failed | timeout | cut_short | other
```

- `url` is the index in the list. The event never has the URL, the target of a redirect, a header or a part of the page.
- **`meta.json` stores the config. Each value of `[http_probe] urls` and `expect` must be `<hidden>` there**, as a secret is (`run/config_json.rs:6`).
- A skipped probe gives no event. Its reason is a count in the next event: `skipped` with `speed_test`, `scan`, `metered`, `other_network`.
- `first_byte_ms` with one URL never says "the line is slow": the server can be slow. A later reader needs two URLs with different servers.

**What the server learns:** public IP address, time, version of linkwatch, and with 288 requests per day the times when this host is on.

### 4.4 TLS time

Proposal: later (D3). `lw-tls` is in the build only with the features `cve` and `alerts`. The probe needs a new feature `tls-probe`, an ADR and a server that permits it.
The TCP targets on port 443 already show if the port opens. What stays unknown: a box that lets TCP pass and stops TLS.

## 5. Context for each datum

"Calibration": can a wrong source be seen. "Second device": can two devices be compared. "After": what must be stored when the source changes after a calibration.

| Group | Calibration | Linux; macOS; Windows | Second device | Cable, Wi-Fi | No data | After | Load and privacy |
|---|---|---|---|---|---|---|---|
| A1–A3 (0668) | Range: a late RTT is above the time limit. A refusal has a known type | L: yes. macOS, Windows: late answer possible (S), refusal not checked; `not_built` | Same refusal on both: not this host | both | no `refused` with `reader_state` on: silence. Without the event: not read | a kernel that refuses the option gives `failed` | free; role only |
| A4–A6 (0669) | Conflict: count of `fails` = `of` - `ok` | all three: same code | the same target fails on both | both | `ok` = `of`: nothing failed. Field absent and `ok` < `of`: old session | a new target list starts a new session (`session_choice.rs:18`) | D4; index only |
| A8 (0669) | none: no second source | L; the others need the hop search first | the class can differ: compare it | both | `reader_state` `off` when `isp_hop_auto` is off | the note of a new hop exists | free; class |
| A9–A12, F1, F2 (0667) | F2: range. F1: conflict, a reset with a smaller router uptime | A9, A10, F1: all. Others: L | F2 is needed to put two sessions on one time line | both | this is the purpose of the event | each change is an event | free; F1 is hidden from guests |
| B1–B6 (0670) | B3: range, not above the time since the start of the host | L. macOS: route socket, not checked. Windows: `NotifyUnicastIpAddressChange`, not checked | the address that both want | both | `not_seen` of the `rtnl` event exists | `mtu_changed` | free; no address |
| B7, B8 (0671) | Conflict: `gateway6` must be in the list | L; the others not checked | hashes differ by session: compare the count | both | empty list = no router; `failed` = not read | each change is an event | 1 local dump per minute; hash |
| C1–C4 (0672) | R: a public server must give `nxdomain`. If it does not, the path rewrites | all three: own packets | the same path gives the same result | both | `no_answer`, `not_sent`; key off: `reader_state` `off` | a new server is a new class or `changes` | 0.1 MB per day and path; random name |
| D1–D6 (0673) | D6: conflict with the channel of the scan | L. macOS: no source found. Windows: reason code only with a capability | other access point or band: say so | Wi-Fi | `not_here` on a cable; a driver without the value: field absent | each change is an event | free; no country, no SSID |
| E1–E5 (0674) | E1: conflict with `net` (portal, but the targets answer ICMP) is the case that counts | L with NetworkManager or networkd; others `not_built` | portal state can differ for each device | both | `check: off` = not read | a changed check URI: event with `check` | free; class |
| E6 (0675) | two URLs; the class `ok` one time before a fault counts | all three: own client | compare the class, not the time | both | off: `reader_state` `off` | a changed URL list: the config note of the session, and `reader_state` | 0.3 MB per day and path; section 4.3 |

## 6. Size of the data

Base: a day is 120.6 MB plain and 10.3 MB gzip (`docs/ROADMAP.md` §9). All values are estimates, plain, for one path.

| Data | Size per day |
|---|---|
| A4 on a day with no internet at all | 5 MB |
| A5, IPv4 and IPv6, 1 tick per second | 5 MB |
| F1, F2 | 0.5 MB |
| All events of groups B, C, D and E1 to E5 | less than 0.2 MB |
| D5, 20 access points, 96 scans | 0.13 MB |
| E6 | 0.05 MB |

## 7. Which tests each step needs

1. One test for each of the three states: value, missing, not read. A test must fail when two of them look the same.
2. One old session without the field, and one new session with an unknown value of each enum.
3. One evidence bundle and one guest view with the new event: no address, URL, name or country.
4. The bound: 1000 changes in one minute give at most the stated number of events and the right count.
5. For 0668 and 0669: `ok`, `err`, `rtt_ms` and the path state are equal with and without the new code. No golden file changes.

## 8. Part 4: steps

| Task | Size | Content | Depends on |
|---|---|---|---|
| [0667](../../tasks/0667-reader-state-event.md) | m | `reader_state`; A9 to A12, F1, F2 | – |
| [0668](../../tasks/0668-who-refused-and-late-answers.md) | m | A1 to A3 | 0641, 0667 |
| [0669](../../tasks/0669-which-target-failed.md) | m | A4 to A6, A8 | 0641, 0667 |
| [0670](../../tasks/0670-addresses-and-lease-renewals.md) | m | B1 to B6 | 0667 |
| [0671](../../tasks/0671-ipv6-routers-on-the-link.md) | m | B7, B8 | 0670 |
| [0672](../../tasks/0672-dns-answers-and-two-tests.md) | m | C1 to C4 | 0667, D2 |
| [0673](../../tasks/0673-wifi-failed-connections-and-scan-details.md) | m | D1 to D6 | 0649, 0667 |
| [0674](../../tasks/0674-web-signs-without-a-new-contact.md) | m | E1 to E5 | 0667 |
| [0675](../../tasks/0675-http-probe-off-by-default.md) | m | E6 | 0674, D1 |

Order: 0667 first. Then 0670, 0672 and 0674 can run at one time. 0668 and 0669 come after 0641; 0673 comes after 0649.
Each step merges alone and is useful alone. All steps add a kind in `lw-model/src/model.rs` and a rule in `redact.rs`: merge them one after the other.
Later readers, one line: a rule reads A1 and A2 first, because they change "timeout" into a place or a delay.

## 9. Part 5: decisions for the owner

**Owner answer, 2026-12-22: the recommendation (a) of each row, D1 to D4.** Later the same day: collect everything that is possible. So the rows B9, B11, D7, F3, F4 and F5 change from "later" to "now" (task 0677; B9 and B11 moved to 0670). Row F7 changes too: a history of the devices after a yes for each network (task 0690), with a warning and options to delete and mask.

| # | Question | Options | Recommendation and reason |
|---|---|---|---|
| D1 | How does the HTTP probe start? | a) off by default; the user's URL or `system`; b) on by default with a public server; c) no probe | **a.** No public server was found whose terms allow it. The signs of 4.2 work without it |
| D2 | May linkwatch run the DNS tests R and N by default? | a) both on; b) only R; c) both off | **a.** No new party gets a packet, and the names are random. The load is below 0.1 MB per day. N is not yet proved: 0672 tests it on the lab host first |
| D3 | TLS handshake time? | a) later; b) now, with the feature `tls-probe` and an ADR | **a.** It has the same problem with the servers and adds the TLS code to the build. No open question needs it today |
| D4 | Store the RTT of each target? | a) always; b) only at the levels `diagnose` and `deep`; c) never | **a.** Nobody can make it later, and you asked for all data. The price is about 5 MB per path and day, 8 % of the day for two paths. A4 does not wait for this decision |

## 10. Sources (read 2026-12-22) and what is not checked

- [S1] NetworkManager D-Bus types (`NMConnectivityState`): <https://networkmanager.dev/docs/api/latest/nm-dbus-types.html>. [S2] Device interface: <https://networkmanager.dev/docs/api/latest/gdbus-org.freedesktop.NetworkManager.Device.html>.
- [S3] RFC 8910, DHCP option 114 and the RA option. [S4] RFC 6761, section 6.4: <https://www.rfc-editor.org/rfc/rfc6761#section-6.4>. [S5] RFC 5737: <https://www.rfc-editor.org/rfc/rfc5737>.
- [S6] <https://www.gstatic.com/robots.txt>. [S7] Google Terms of Service: <https://policies.google.com/terms>. [S8] Apple, hosts for enterprise networks: <https://support.apple.com/en-us/101555>.
- [S9] Microsoft Terms of Use: <https://www.microsoft.com/en-us/legal/terms-of-use>. [S10] Mozilla Acceptable Use Policy: <https://www.mozilla.org/en-US/about/legal/acceptable-use/>.
- [S11] Cloudflare website terms: <https://www.cloudflare.com/policies/terms/>. [S12] Text of the Debian package `network-manager-config-connectivity-debian`, from a search result; the page itself was closed for programs.
- [S13] Cloudflare One client and firewalls: <https://developers.cloudflare.com/cloudflare-one/team-and-resources/devices/cloudflare-one-client/deployment/firewall/>. [S14] RFC 8910: <https://www.rfc-editor.org/rfc/rfc8910>.
- [S15] systemd source, `src/network/networkd-state-file.c`. [S16] wpa_supplicant source, `wpa_supplicant/dbus/dbus_new.c` (a public copy). Its official D-Bus page does not name the three values.
- Kernel source, branch `master`: `net/ipv4/ping.c`, `net/ipv4/icmp.c`, `net/ipv6/addrconf.c`, `net/ipv6/ndisc.c`, `include/uapi/linux/{rtnetlink,if_addr}.h`.

**Not checked:** a real run of any part on a Linux host; test N; how NetworkManager writes two routers with one metric; which drivers send a failed `CMD_AUTHENTICATE`; which ICMPv6 codes the kernel drops; if a phone hotspot gives `metered`;
the terms of the GNOME, Ubuntu, Fedora and Arch servers; macOS and Windows sources that the table marks so. All sizes are estimates.
