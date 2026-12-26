# Router telemetry: what the router itself can tell (spec for tasks 0239, 0233, 0234)

Status: 2026-12-22, D1 decided: nothing is built now, because no OpenWrt router is there for the test.
D2 to D5 are open. Docs only. Base: 6d3c56f4.
Since then task 0687 is built: UPnP gives more values ([collection-inventory.md](collection-inventory.md) section 3.6).
Tasks: [0239](../../tasks/0239-a8-telemetry-source-trait.md) (types),
[0233](../../tasks/0233-n15-router-telemetry-adapters.md) (adapters and rules),
[0234](../../tasks/0234-n16-access-line-stats-from-the-modem.md) (access line).
Vendor facts carry a mark [S1]..[S16]: the list with links and dates is section 8.
"Unknown" means that no source was found. "Not checked" means that nobody looked.
Dropped task ids in this file: 0239 is part of 0233.

## 1. What a user gets

| Case | What the report can say | What it needs |
|---|---|---|
| Router overloaded | "The router's processor was at its limit when the gateway stopped answering." | processor load from the router |
| NAT table full | "The router's connection table was full (65 500 of 65 536): do not call the provider for this drop." | entry count and a fixed maximum |
| Access point threw us out | "The access point's own log shows that it removed this device." | access point log and synchronized clocks |

One more case is cheap: a **true router restart**. Today `uptime_s` is the uptime of the WAN
connection [S1], so the report can only say "WAN reconnected" (task 0541).
Task 0687 (built) stores a restart number of the UPnP search answer (section 4.4). No rule reads it.

**A locked router** (no password for the owner, no SNMP): all of this stays unknown. The report
stays as it is today. An absent value is "unknown", never "good".

**How many homes can use this.** The share of home routers that give processor load, a connection
table or an access point view to their owner is **unknown**. The nearest number found: 76 % of
46 614 routers had UPnP enabled in January 2019 [S2]. That sample is the users of one free scan
tool, not a random sample. UPnP enabled also does not prove that the status can be read, and UPnP
gives none of the three cases. Plan for a minority of users.

## 2. Sources

"Tree" = the crate or code that is in the repository now.

| Source | Gives | Does not give | Access | Tree | Risk |
|---|---|---|---|---|---|
| UPnP IGD (now) | WAN state, WAN connection uptime, bytes, link rates [S1]; since 0687 also packet totals, outside address class (second NAT), NAT state, count of port rules, IPv6 firewall, restart number | processor, memory, table, clients, router uptime | none | `crates/lw-router/src/lib.rs` | low |
| OpenWrt ubus over HTTP | router uptime, memory [S3]; table count and maximum by `file read` [S4]; signal of each client at the access point [S5] | processor load in %: only the load average [S3]; `/proc/stat` needs an extra access rule | a login of the router; a read-only one needs a manual setup [S6] | on-demand audit: HTTP and JSON, no new crate | clear-text password on the LAN |
| SNMP v2c | processor load, memory, router uptime [S7] | connection table and client signal: not in the MIBs that were checked | the SNMP service on, a community | `snmp2` 0.5.3 | the community is clear text |
| MikroTik REST | processor load, memory, router uptime [S8]; table count and a **movable** maximum [S9]; signal of each client [S10] | a fixed table maximum | a user in an own group with `read,api,rest-api` [S11] | on-demand audit: HTTP and JSON | clear-text password over HTTP; the router log gets a line for each login [S11] |
| TR-064 | uptime, device log, DSL line values, signal as a number with no unit named [S12] | processor, memory and table: not found in the DeviceInfo service | a user with the **Configuration** right [S12] | on-demand audit: digest, `md-5` | the stored password can change the router |
| SSH | everything that a shell can read | nothing standard: each command is per vendor | a shell login | **no crate** | a shell password; C and assembly code (D4) |

Facts that change the design:

1. **SNMP processor load is a one-minute average** [S7]. A peak of 10 s is invisible.
2. **SNMP `sysUpTime` restarts with the SNMP service.** `hrSystemUptime` is the host [S7]. Only the
   second one can prove a restart. The audit reads `sysUpTime` today.
3. **OpenWrt gives processor load only with an extra access rule.** The checked LuCI rules allow
   the two table files [S4], not `/proc/stat`. Two reads of `/proc/stat` give the load.
4. **The MikroTik maximum grows while free RAM is available, up to 1 048 576** [S9]. "95 % of the
   maximum" is not "full" there.
5. **TR-064 has no read-only right for these actions** [S12]. It is one vendor's extended set.
   So TR-064 is not a telemetry source. It stays in the on-demand audit.
6. **Temperature and reboot reason have no checked source.** They leave the plan of task 0233.

## 3. Types

### 3.1 The seam: no trait

The smallest seam is the record that exists. The analysis reads only `RouterSample`. An adapter
is one plain function that returns a partial reading. `router_loop`
(`crates/lw-run/src/observer.rs`) merges it with the UPnP result and writes **one** sample for each
poll.

- A `match` on the adapter kind selects the function, as `RouterAdapterKind` does in the audit.
- The caller is one loop, and only one adapter is active. A trait would add a type with no second
  user, and async calls through it. A test can write a `RouterSample` directly.
- Two samples for one poll are wrong: two sources would mix two uptimes and make false resets.

Therefore **task 0239 closes with the types and the merge only**. Its scenario 2 ("a fake adapter
emits a reboot event") becomes: a sample with `sys_uptime_s` that went back.

### 3.2 New optional fields of `RouterSample`

| Field | Type | Source | Note |
|---|---|---|---|
| `sys_uptime_s` | `Option<u64>` | OpenWrt, SNMP (`hrSystemUptime`), MikroTik | never written into `uptime_s`, which is the WAN connection |
| `cpu_pct` | `Option<f64>` | SNMP, MikroTik, OpenWrt with the extra rule | SNMP: the busiest processor; MikroTik: all processors combined [S8] |
| `mem_used_pct` | `Option<f64>` | all three | shown only, no rule (section 4.5) |
| `conntrack_count` | `Option<u64>` | OpenWrt, MikroTik | |
| `conntrack_max` | `Option<u64>` | OpenWrt only | **only a fixed maximum**. The MikroTik adapter leaves it empty |
| `ap_clients` | `Vec<ApClient>`, default empty | OpenWrt, MikroTik | only our own interfaces: `{ iface, signal_dbm }` |

- `ApClient` holds the interface name, not the MAC. The adapter compares MACs in RAM and drops all
  other clients. Their number is not stored: no rule reads it.
- Task 0233 asked for `log_lines`, `wan_session`, `temp_c` and `reboot_reason`. None is added. Raw
  log lines hold the MACs of other people. `wan_status` exists already.
- An access point log hit (only if D5 = yes) is a typed event with the interface, the time and a
  template name. It is never the text of the line.

### 3.3 The new record for task 0234

`LineSample { kind: docsis | dsl | gpon | lte, .. }` is a record of its own. It has another source
(often a modem), another period (30 s or more) and no field in common with `RouterSample`. Its
fields belong to the spec step of 0234: only the DSL source [S12] was checked here.

### 3.4 Old and new readers

| Reader | New `RouterSample` field | New `LineSample` record |
|---|---|---|
| Old binary, new session | ignores the field (`docs/CONTRACTS.md`, "Session format") | reads `Record::Unknown`, keeps the line |
| New binary, old session | `None`: unknown | no such lines |
| Evidence bundle | numbers pass, strings and lists are dropped: `ap_clients` does not leave the host | needs a rule, else only time and kind |
| Web, not the owner | numbers are visible, as `uptime_s` is today; `ap_clients` must be removed | needs a rule |

No version step: no field is renamed, removed or changed in meaning (ADR 0018). Add the names to
`testdata/compat/session-fields.txt`.

### 3.5 Size and memory (calculated, not measured)

- **Day.** Four new router numbers and one `sys_uptime_s` are about 105 bytes, one `ap_clients`
  entry about 45 bytes. 150 bytes × 5760 polls = 0.86 MB plain, about 0.07 MB gzip (ratio 11.7).
  A whole day is 120.6 MB plain and 10.3 MB gzip (ROADMAP §9): +0.7 %.
- **Memory.** `RouterAcc` keeps no samples (task 0615). It gets, for each of the two rules, a list
  of spans of at least two high polls, 24 bytes each. Spans with a gap of 60 s or less are joined,
  so a day has at most about 900 spans: 22 kB a day, 1.3 MB in 60 days for each rule.
- Restart times: 24 bytes for each restart. `sys_uptime_s` needs only the last value.
- Signals: counts by 1 dB, a fixed size.
- Sum at the worst: about 2.6 MB in 60 days. The test limit is 55 000 kB, and the measured growth
  is 42 744 kB. The build must measure this with the 60-day test again.

## 4. Rules

### 4.1 Frame for all rules

1. A router value is a **hint**. It never joins `router_side` in `attribution/network.rs`.
   `router_side` contradicts every host suspect, so a busy router would hide our own speed test.
   The one exception is a proven restart with no own speed test (4.4).
2. The host stays first. With a speed test, own traffic, a late tick, a suspend or a driver reset
   in the episode, the host rules decide as today. The router value is a note only.
3. A rule needs **two** things: the router value and a failure that fits it.
4. Missing polls prove nothing. A full or overloaded router can also refuse our poll.
5. Masking stays. A weak signal or a busy channel can still make the incident `inconclusive`. No
   new value unblinds an incident, except the proven restart.
6. High confidence comes only from today's rules (for example, a second path failed too).

Named limits, all in the `limits` module:

| Limit | Value | Reason |
|---|---|---|
| `ROUTER_CPU_PCT` | 90 | start value, no source: leaves 10 % for measurement error. Check on real data |
| `ROUTER_HIGH_POLLS` | 2 in sequence | one high poll can be the cost of our own request |
| `ROUTER_NAT_FULL_PCT` | 95 | task 0233. Between polls of 15 s the count moves, so 100 % is often missed |
| `ROUTER_LOAD_BEFORE_S` | 60 | the SNMP value covers the last minute [S7] |
| `UPLINK_WEAK_DBM` / `DOWNLINK_GOOD_DBM` | −75 / −60 | task 0233, no external source. Check on real data |

The time window of 4.2 and 4.3 is `[start − 60 s, end]`.

### 4.2 `router_overload`

Inputs: `cpu_pct`; the gateway result of the episode (loss, or RTT over `degraded_gw_rtt_ms`).

| # | Processor | Gateway in the episode | Own activity | Result |
|---|---|---|---|---|
| 1 | high in 2 polls | failed or slow, one path | none | cause `router_overload`, medium |
| 2 | high in 2 polls | failed or slow, both paths | none | the same cause, high (by the second path, as today) |
| 3 | high in 2 polls | answered fast | none | note only: the router answered, so the load does not explain the drop |
| 4 | high in 2 polls | any | speed test or own traffic | host or load-incident rule as today, note only |
| 5 | high in 1 poll | any | any | nothing |
| 6 | below the limit | any | any | nothing. Not "the router is good": a short peak is invisible |
| 7 | absent, or no poll in the window | any | any | nothing, "unknown" |

The text says "at its limit", not "defective". Another device in the home can cause the load.

### 4.3 `router_nat_full`

**Scenario 2 of task 0233 is not correct for a Linux router.** It says "new TCP connections fail,
ICMP is fine". Two checks show the difference:

- linkwatch opens a new ping socket for each probe (`crates/lw-sense/src/probe/icmp.rs`). The
  kernel gives each socket a new identifier [S13]. The identifier is part of the table key. So
  each ping needs a **new** entry.
- With a full table the kernel first removes an entry that is not confirmed. If it finds none, it
  drops the packet [S14]. This applies to ICMP, UDP and TCP in the same way.

So the monitor sees partial loss, `wan_down`, `lan_down` or `dns_down`. Today `wan_down` with a good
gateway blames the line. This rule removes that wrong blame. The TCP result is not an input: failed
TCP with good ICMP makes no episode, because `instant_state` needs only one of the two.

Inputs: `conntrack_count`, `conntrack_max`, the episode with its link up.

| # | Table | Episode | Own activity | Result |
|---|---|---|---|---|
| 1 | ≥ 95 % in the window | loss at or beyond the gateway, or DNS | none | cause `router_nat_full`, medium; no provider request for this incident |
| 2 | ≥ 95 % in the window | the same on both paths | none | the same, high |
| 3 | ≥ 95 % in the window | link down or no address | any | nothing: the table does not break a link |
| 4 | ≥ 95 % | no episode | any | session note: "the table was full at N times, no probe failed" |
| 5 | ≥ 95 % in the window | any | speed test or own traffic | host rule as today, note only: our own connections can fill the table |
| 6 | below 95 % | any | any | nothing |
| 7 | count without a fixed maximum | any | any | nothing (MikroTik) |

This rule works **only with OpenWrt** now. The other checked sources have no fixed maximum.

### 4.4 True restart, from `sys_uptime_s`

The boot time is "poll time − `sys_uptime_s`". It does not use the router clock.
Since 0687 a second source exists: the restart number (`BOOTID.UPNP.ORG`, `lw-model/src/model/router_facts.rs`).
A router should raise it at each restart. Old routers do not send it. The table below does not use it.

| # | Input | Result |
|---|---|---|
| 1 | new boot time inside `[start − 60 s, end + 60 s]` of an episode | cause `router_restart`, high; independent evidence |
| 2 | the same, but our own speed test ran when the drop started | load-incident rule as today, restart as a note: our load can be the trigger |
| 3 | new boot time, no episode near | session note |
| 4 | `uptime_s` went back, `sys_uptime_s` did not | today's `router_reboot` ("WAN reconnected"); text adds "the router itself did not restart" |
| 5 | SNMP value went back from near 42 949 672 s (497 days) | no restart: the 32-bit counter started again |
| 6 | wall clock of the host jumped between the two polls | compare the uptimes only; no boot time |

Line 1 is high because a restart inside the drop proves the router side. It does not say why the
router restarted: a power cut, an update or a person.

### 4.5 Finding `f_uplink_weak`, and what gets no rule

- Inputs: session median of `ap_clients.signal_dbm` for one interface, and of our own signal.
- Access point hears us at ≤ −75 dBm and we hear it at ≥ −60 dBm: finding, not a cause.
- One side absent, or fewer than 20 pairs: nothing. The number 20 is a start value.
- Memory use gets **no** cause. Task 0233 asked for one. A high value is normal when the router
  uses RAM as a cache, and no checked source names a failure limit. The value is shown only.

### 4.6 Access point log (only if D5 = yes)

| # | Log line about our MAC (hostapd words) [S15] | Result |
|---|---|---|
| 1 | "deauthenticated due to local deauth request", within ±15 s, both clocks synchronized | `ap_disconnect`, as a kernel event today |
| 2 | "... due to inactivity" | **no** `ap_disconnect`: the access point did not hear us for a long time (default 300 s) and its test frame got no answer. The cause can be our host |
| 3 | "disassociated" or "deauthenticated" with no reason | nothing: our own device can have asked for it |
| 4 | a clock not synchronized, or its state unknown | nothing (as `clock_unsynced` for the pasted log) |

Scenario 3 of task 0233 uses line 2 as proof of the access point's fault. That is wrong: it would
blame the network for a host fault. The kernel event `WifiDisconnect` with `by_ap` covers most of
line 1 already, so the gain is small.

## 5. Credentials

| Question | Answer |
|---|---|
| Where | A new file `/etc/linkwatch/router-access.toml`: adapter kind, user, password or community. Not in the config: an old binary refuses unknown config keys, so a rollback would not start |
| Rights | `0640`, owner root, group of the service. The reader refuses a file with wider rights, as for the web token (`crates/lw-config/src/credentials.rs`) |
| Who writes it | A CLI command as root. It reads the password from the terminal without echo, not from an argument. The web page cannot set or read it |
| Who reads it | The service user and root. **Not encrypted**: a key on the same host adds nothing |
| In RAM | The type `Secret`: hidden in `Debug` |
| Never | In a log, session, support pack, evidence bundle, API answer or web page. Also not the user name and not the router's error text. They show only "no access" |
| Where it is sent | Only to the gateway of a measured path that passes `validate_local_host`, never to a redirect target or to an address from a reply |
| Requests | A fixed list in the code. No request text from a user. HTTP `POST` only for ubus calls that read |
| Limits | 3 s for each request, 64 KiB for each reply, off the probe loop |
| Wrong password | One warning, then one try in 10 minutes. Else we can lock the account or fill the router log |

**Clear text.** The three candidate adapters send the secret over plain HTTP or SNMP v2c. A device
that can read LAN traffic can read it. MikroTik offers HTTPS [S11], but our TLS client is only in
the `cve` and alert features. So the setup must ask for an own router user that can only read, and
must say this risk in one sentence. An ordinary OpenWrt login of `root` can write everything [S6].
The adapter refuses the user `root`.

Polls: OpenWrt and SNMP every `interval_s` (at least 10 s). MikroTik every 60 s, because each login
makes a log line [S11]. No adapter poll starts while our own speed test runs.

## 6. Build plan

The coordinator gives the task ids. All steps stay behind the feature `router-audit` (ADR 0004: no
new feature). "HW" = can be tested without the hardware.

| Step | Work | Size | Pass or fail | HW |
|---|---|---|---|---|
| B1 = 0239 | The fields of 3.2, one merged sample, bounded `RouterAcc` | s | no golden change; an old session loads; a new sample loads in the old reader test; the 60-day memory test passes | yes |
| B2 | Credentials file, CLI command, loop also without UPnP | m | a search for the test secret in log, session, pack, bundle and API finds nothing; a file with rights `0644` is refused | yes |
| B3 | OpenWrt adapter: uptime, memory, table; `/proc/stat` when allowed. Setup text for the read-only user | m | a fake server: good reply, wrong password, no right, 65 KiB reply, slow reply. Each absent value is `None` | parser yes; **the setup text and the access rule: no** |
| B4 | Rules 4.2 to 4.4 in the core | m | one test row for each line of the three tables | yes |
| B5 | Surfaces: headline, Markdown, support pack, web page EN and UK, advice, alerts; no provider request with `router_nat_full` | m | the agreement table has one row for each cause; an old reader opens a report with a new cause, or the version rule covers it | yes |
| B6 | SNMP adapter with `hrSystemUptime` | s | recorded replies with generic names; the counter restart of 4.4 line 5 | parser yes; **real agent: no** |
| B7 | Signal at the access point and `f_uplink_weak` (OpenWrt) | s | other clients' MACs are in no output; the pair rule | parser yes; **real signal: no** |
| B8 | MikroTik adapter: processor, memory, uptime, table count | s | as B3; `conntrack_max` stays empty | parser yes; **REST user group: no** |
| B9 | Access point log, only if D5 = yes. First collect real log lines | m | one row for each line of 4.6 | **no** |
| L1.. | 0234: first a spec of the `LineSample` fields with checked sources, then one adapter for each step | s, then m each | clean counters and a silent modem change no verdict | parser yes; **values: no** |

B1, B2, B3, B4 and B5 are the smallest useful set. B4 gives nothing to a user before B3.

**A real router of the owner is necessary for:** B3 (does the read-only user get the two table files
and `/proc/stat`), B6, B7 and B8 (is the source there at all), B9 (log text and clock). An OpenWrt
virtual machine can possibly replace the router for B3. That was not checked.

**Steps for one vendor only:** B3, B7, B8 and B9. Rule 4.3 has one source, OpenWrt.

## 7. Decisions for the owner

| # | Question | Options | Recommendation and reason |
|---|---|---|---|
| D1 | Build now? | a) nothing now; B1 to B5 when a router is there for the test. b) B1 to B5 with OpenWrt now. c) all steps now | **a**. The share of homes is unknown, and the current direction is macOS and Windows. B1 alone would add fields that nothing writes. If the owner has an OpenWrt router and wants this: **b** |
| D2 | Session format: five optional number fields and `ap_clients` in `RouterSample`; later the record `LineSample` | a) yes, no version step. b) a new record for all router telemetry. c) no | **a**. An old reader ignores them. The cost is about 0.7 % of a day. Fields without a source stay out |
| D3 | A router password stored on the host, sent in clear text on the LAN | a) a root-owned file, read-only router user only. b) RAM only, typed again after each restart. c) not stored, no adapter | **a**. With b, the telemetry stops after each restart of the service. No answer blocks B2 and all adapters |
| D4 | SSH | a) no. b) `russh` with `ring`. c) a call to the `ssh` program | **a**. `russh` needs `aws-lc-rs` or `ring` [S16], and both contain C or assembly code. `ring` is in the tree since 0495, so C code alone does not decide it. The reasons are: the service would store a shell password, and routers have no common read-only commands. Subprocesses are forbidden. Close the SSH line of 0233 |
| D5 | Read the access point log | a) no, until real log lines show a case that the kernel event misses. b) yes, step B9 | **a**. It reads the MACs of all clients, needs two synchronized clocks, and most of the gain exists already |

## 8. Sources

All were read on 2026-12-22. "main" or "master" = the source code of that day.

| Mark | Source |
|---|---|
| S1 | UPnP Forum, [WANIPConnection:1](https://upnp.org/specs/gw/UPnP-gw-WANIPConnection-v1-Service.pdf), v1.01: `Uptime` is the time that "this connection has stayed up" |
| S2 | Trend Micro, 2019-03-06, [UPnP-enabled connected devices in the home](https://www.trendmicro.com/en_us/research/19/c/upnp-enabled-connected-devices-in-home-unpatched-known-vulnerabilities.html) |
| S3 | OpenWrt [procd](https://github.com/openwrt/procd), `system.c`, `system info`, master |
| S4 | OpenWrt [LuCI](https://github.com/openwrt/luci), `luci-mod-status-index.json`, master; Linux [nf_conntrack sysctl](https://www.kernel.org/doc/html/latest/networking/nf_conntrack-sysctl.html) (read as the source file) |
| S5 | OpenWrt [openwrt](https://github.com/openwrt/openwrt), hostapd `ubus.c`, `get_clients`; LuCI `luci-mod-network.json` allows it, main and master |
| S6 | OpenWrt [rpcd](https://github.com/openwrt/rpcd), `file.c`, and the default `rpcd.config`: `root` has read `*` and write `*` |
| S7 | [RFC 2790](https://www.rfc-editor.org/rfc/rfc2790.txt), March 2000 (`hrProcessorLoad`, `hrSystemUptime`, `hrStorageUsed`); [RFC 3418](https://www.rfc-editor.org/rfc/rfc3418.txt), December 2002 (`sysUpTime`) |
| S8 | MikroTik manual, [system resource](https://manual.mikrotik.com/docs/cli-reference/system/resource/): `uptime`, `free-memory`, `total-memory`, `cpu-load` ("combined for all CPUs") |
| S9 | MikroTik manual, [connection tracking](https://manual.mikrotik.com/docs/firewall-and-quality-of-service/connection-tracking) |
| S10 | MikroTik manual, [Wi-Fi registration table](https://manual.mikrotik.com/docs/cli-reference/interface/wifi/registration-table/): `mac-address`, `signal` |
| S11 | MikroTik manual, [REST API](https://manual.mikrotik.com/docs/developer-guides/rest-api) |
| S12 | FRITZ! TR-064 documents, [fritz.support](https://fritz.support/resources/): First Steps v60, 2026-03-26 (rights); DeviceInfo, 2025-08-07; WLANConfiguration, 2026-10-19; WANDSLInterfaceConfig |
| S13 | Linux [ping.c](https://github.com/torvalds/linux/blob/master/net/ipv4/ping.c), `ping_get_port`; [nf_conntrack_proto_icmp.c](https://github.com/torvalds/linux/blob/master/net/netfilter/nf_conntrack_proto_icmp.c) |
| S14 | Linux [nf_conntrack_core.c](https://github.com/torvalds/linux/blob/master/net/netfilter/nf_conntrack_core.c), `__nf_conntrack_alloc`, `early_drop`, `nf_conntrack_in` |
| S15 | hostapd `sta_info.c`, `ieee802_11.c`, `hostapd.conf`, read in the [Android copy](https://android.googlesource.com/platform/external/wpa_supplicant_8/), main. OpenWrt can use other patches: not checked |
| S16 | [russh](https://github.com/Eugeny/russh) README, 0.63; [ring](https://github.com/briansmith/ring) README |

Not read: the OpenWrt wiki (it refuses automated reading) and the MikroTik log page. Not checked: a
real router of any kind, and all sources of 0234 except DSL over TR-064.
