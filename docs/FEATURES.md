# linkwatch Features & Architecture

Technical reference of what `linkwatch` does. To install it and to read a result, start with [INSTALL.md](INSTALL.md).

This page describes the next release. The newest release, 1.1.1, does not have the parts with the mark *(next release)*.

---

## 1. Design Guarantees

- **No own `unsafe`, no subprocesses:** The workspace sets `unsafe_code = "forbid"` for each crate. The crypto library `ring` *(next release; 1.1.1 has `rustls-rustcrypto`)* has C and assembly parts. All probes, netlink Wi-Fi queries, sysfs/procfs reads, UPnP/SOAP, HTTP Digest, OpenWrt `ubus`, SNMP v2c, and HTTPS requests run through sockets and Rust crates. Never invokes `ping`, `iw`, `ip`, `curl`, or `snmpwalk`.
- **Explicit timeouts & bounded memory:** Every socket read, connect, discovery, and channel queue is bounded. Slow web clients or full storage channels never stall the per-second monitor loop.
- **Privacy by design:**
  - LAN device sweeps (`lan_s`) store and transmit only integer counts (`probed`, `ping_alive`, `arp_alive`, `unique_seen`). MAC deduplication hashes addresses in memory using a per-run salted hasher (`DeviceCounter`, capped at 4096 entries); the sweep stores no IP or MAC list. Other records do hold addresses: a session stores the MAC of the router, and the names and BSSIDs of the Wi-Fi networks in range.
  - Router probe credentials (`username`, `password`, `community`) live only in RAM during a single `POST /api/router/probe` call, are redacted from `Debug` formatting (`[redacted]`), and are never written to disk or returned in HTTP responses.
- **Offline-first Web UI:** HTML, ES modules, and CSS are compiled in (`include_str!`), require no CDN or Node at runtime, and enforce strict Content Security Policy (`default-src 'self'`, `form-action 'none'`, no inline scripts/styles).
- **What goes to the internet:** the probes and the speed test (plain HTTP); the CVE lookup, only when you press the button; the pushes, only with `[alerts] enabled = true`; STUN, only with `targets.stun`. There is no telemetry and no version check.

---

## 2. Multi-Layer Probing & Cross-Path Verdict Attribution

For every configured or auto-detected physical interface (bound with `SO_BINDTODEVICE`), each tick probes multiple layers in parallel:

| Layer | Mechanism | What failure isolates |
|---|---|---|
| **Link** | `sysfs` / `getifaddrs` (`crates/lw-sense/src/link.rs`) | Unplugged cable, interface down, disassociated Wi-Fi |
| **Wi-Fi** | `nl80211` generic netlink (`crates/lw-sense/src/wifi/`) | Weak RSSI, busy channel airtime, high TX retries, disconnects, roaming |
| **Router (GW)** | Unprivileged `SOCK_DGRAM` ICMP + optional UPnP IGD | Local Wi-Fi hop or gateway hang/reboot |
| **ISP hop** | TTL-limited probe (`IP_TTL 2..=4` via `IP_RECVERR`) to the first IPv4 hop after the router that is not in your home. It must answer echo; else there is no ISP hop. A private address (10.x, for example) counts as the ISP unless it answers within 1 ms of the router: then it is a second router of the home | Access modem / DOCSIS / DSL / FTTH line fault |
| **Internet** | Multiple public IPs (ICMP + TCP connect to `:443`) | Upstream transit outage (only `WanDown` when **all** internet targets fail) |
| **DNS** | Hand-built UDP DNS A-record query to system or configured resolvers | DNS resolution fault independent of IP connectivity |
| **Public address** (optional) | A STUN Binding request (RFC 8489, UDP, bound to the interface, 1 s timeout) to the servers of `targets.stun`, every 5 min per good path and once after a path recovers. **Off by default** (empty list): a STUN server is a third party, and it sees the public address. Only a salted hash and a class (`public`, `cgnat`, `private`, `unknown`) are stored, in a `public_addr` event on the first answer of a run and on a change; never the address. No answer is no data, never an outage. Cost: about 24 packets per hour and 30–45 KB per day per path | Provider reconnect with a new address; CGNAT (collected only: no verdict reads it yet) |
| **Speed** | Periodic plain HTTP/1.1 download (`crates/lw-speed/src/lib.rs`, one interface at a time, skipping TCP warmup window). The addresses of `speed.urls` are tried in order; a redirect to HTTPS or a web page in place of the file is a failed try, not a speed. Default: every 6 h, at most 8 s and 50 MiB per test (about 200 MiB per day per interface) | Evening / peak bandwidth throttling or bufferbloat under load |

### Debouncing & Cross-Path Verdicts
- Raw per-tick probes are recorded unconditionally (`samples-YYYYMMDD.jsonl`).
- State transitions (`Ok`, `Degraded`, `LinkDown`, `NoIp`, `LanDown`, `IspDown`, `WanDown`, `DnsDown`) require the new state to hold for `classify.debounce_s` seconds (default `3.0`; converted to ticks with max(1, round(seconds / probe interval)), so it means the same on every profile; the old tick keys `debounce`/`window` are deprecated and used only when the seconds key is unset), eliminating single-packet jitter false alarms while preserving 1–2 s glitches as **micro-drops** in analysis.
- Comparing active interfaces at the same timestamp produces a cross-path verdict (`AllOk`, `WifiProblem`, `WiredProblem`, `RouterProblem`, `LineProblem`, `InternetProblem`, `UpstreamProblem`, `RouterOrBeyond`, `Dns`, `Mixed`, `SinglePath`). `Mixed` means that paths fail at different layers at the same time. `UpstreamProblem` means that every path fails beyond the router and the answers of the ISP hop do not show whether the line or the internet failed (ADR 0009). `RouterOrBeyond` means that every path fails beyond the first link and none proves that the router answered through the outage, so the router and the connection behind it cannot be told apart (ADR 0027).

### Measurement Profiles
- `light`: 5 s tick interval for constrained boards.
- `standard`: 1 s tick interval (default).
- `detailed`: 0.5 s tick interval with per-second Wi-Fi stats.
- All sessions store their complete configuration in `meta.json` and normalize metrics by time/rate so sessions with different profiles remain comparable.

---

## 3. Wi-Fi Diagnostics & Passive Security IEs (`crates/lw-sense/src/wifi/`)

Implemented over hand-parsed `nl80211` generic netlink attributes and TLVs:
- **Station stats:** RSSI (instant + signal average), TX/RX bitrates, cumulative TX retries and failures, connected BSSID, frequency/channel, channel width (20/40/80/160 MHz), and `power_save` state.
- **Channel survey:** Airtime busy/noise ratios (`ChannelLoad`) handling driver counter resets.
- **Busy channel against its usual level** *(next release)*: the report names the time when a channel was much busier than usual in this session, with both numbers, as a likely reason. An outage in this time blames neither the router nor the line without other evidence (ADR 0025).
- **MLME kernel events:** Disconnections (`wifi_disconnect`) capture reason codes and whether initiated by the AP (`by_ap`) or locally, plus roaming across BSSIDs (`roam`) and AP channel switches (`channel_change`).
- **Passive beacon / probe-response Security IEs (`ScanBss`):**
  - Parses RSN (`IE 48`), WPA1 (`IE 221` MS OUI `00:50:F2:01`), WPS (`IE 221` MS OUI `00:50:F2:04`), and `BSS_CAPABILITY` privacy bit (`IE` + NL80211 capability).
  - Extracts `security` (`Open`, `WEP`, `WPA`, `WPA2`, `WPA2-TKIP`, `WPA2/WPA3`, `WPA3`), `wps` (`bool` when WPS IE is present), and Protected Management Frames (`pmf`: `required`, `optional`, or omitted).
  - Displayed in the **Diagnostics** tab scan table with status pills and WPS badges.

---

## 4. Observer Health vs Network Incidents (`crates/lw-sense/src/host.rs`)

Measures the monitoring box itself (`host-YYYYMMDD.jsonl`, default every 10 s):
- CPU %, 1-minute load average, RAM %, disk free bytes, CPU thermal zone temperature, NTP synchronization status, and Wi-Fi `power_save` flags.
- **Raspberry Pi hardware health:** reads undervoltage / throttling bitmask (`rpi_throttled`, `throttled`).
- **Anomaly protection:** detects `ifindex` changes (driver/firmware resets), monotonic-vs-wall clock jumps, and OS suspend gaps (`CLOCK_BOOTTIME` vs `CLOCK_MONOTONIC`).
- Outage episodes caused by off-channel Wi-Fi scans, monitor loop overruns, host throttling, or OS suspend are classified with `origin = "observer"` and excluded from network availability and incident totals.

---

## 5. Router UPnP IGD Telemetry & LAN Device Sweep

### UPnP IGD Poller (`crates/lw-router/src/lib.rs`)
- Disabled by default (`[router] enabled = false`). When enabled, discovers the gateway's IGDv1/IGDv2 description XML via SSDP (`M-SEARCH` restricted to the gateway IP) or explicit `upnp_url`.
- Polls SOAP `GetStatusInfo`, `GetCommonLinkProperties`, `GetTotalBytesReceived`/`Sent` (and `GetTotalPacketsReceived`/`Sent`), computing WAN Mbit/s, packet/s rates, uptime, physical link status, and `bytes_saturated` (when 32-bit router counters clamp at `i32`/`u32::MAX`).
- In the pause after a poll, asks what the router says about itself (*next release*, event `router_facts`): `GetExternalIPAddress` after each poll (stored only as a class and a salted hash, event `public_addr`), and each hour `GetNATRSIPStatus`, `GetConnectionTypeInfo`, `GetIdleDisconnectTime`, `GetFirewallStatus` (IPv6) and `GetGenericPortMappingEntry` (a count, at most 64 requests). It only reads: it never adds or deletes a port rule. No report uses these values yet.

### Active LAN Device Count (`crates/lw-sense/src/lan.rs`)
- Disabled by default (`[intervals] lan_s = 0`; valid `0` or `>= 60` s).
- On subnets `/22` through `/30` (`<= 1022` hosts), sends concurrent unprivileged ICMP echoes (`IN_FLIGHT = 32`), forcing kernel ARP resolution even for ICMP-silent devices, then inspects `/proc/net/arp` to count resolved neighbours (`arp_alive`) alongside `ping_alive` and `unique_seen`.
- Rendered on the timeline chart alongside outages and RTT to reveal whether evening stalls correlate with device spikes.

---

## 6. Router Diagnostics Module (`crates/lw-router/src/audit.rs`, feature `router-audit`)

Read-only router auditing accessible from the **Diagnostics** tab and `/api/router/*`:

### Modular Adapters
1. **`upnp`** (no credentials): fetches IGDv1/v2 device XML + status + link properties (`vendor`, `model`, `firmware_hint`, `admin_url`, `uptime_s`, WAN rates).
2. **`snmp`** (SNMP v2c over UDP `:161`, default community `public`): queries standard MIB-II OIDs (`sysDescr`, `sysUpTime`, `sysName`, `ifNumber` under `1.3.6.1.2.1.*`) plus `ifDescr`, `ifInErrors`, `ifOutErrors`, and `ifOutDiscards` on interfaces `1..=8` to flag non-zero port errors.
3. **`tr064`** (HTTP SOAP on gateway port `49000`, `/upnp/control/deviceinfo`): queries `DeviceInfo:1#GetInfo` unauthenticated or with RFC 2617 HTTP Digest MD5 auth (`username`/`password`) for `NewManufacturerName`, `NewModelName`, `NewSoftwareVersion`, `NewUpTime`, `NewHardwareVersion`.
4. **`openwrt`** (LuCI `ubus` JSON-RPC over HTTP `/ubus`): authenticates `session.login`, queries `system.board` (`model`, release description/version, kernel) and `system.info` (`uptime`).
5. **`mikrotik`** (RouterOS REST over local HTTP `/rest/system/resource` and `/rest/system/routerboard`, optional Basic auth): reads board/model, RouterOS version, RouterBOARD firmware, uptime (`parse_mikrotik_uptime`), architecture, CPU load, and free memory.
6. **`http`** (HTTP `GET /` on port `80`, optional Basic auth): reads `Server` response header and HTML `<title>` banner.
7. **`auto`**: runs `upnp`, then `http`, then `snmp` when a community is given. With a password it also runs `openwrt`, then `tr064`, then `mikrotik` (when the firmware is still unknown).

### Gateway LAN Port Scan
Fast concurrent TCP connect check (650 ms timeout per port) on RFC1918/loopback gateway ports:
- `21 (FTP)`, `23 (Telnet)` -> risk **`high`** if open.
- `80 (HTTP)`, `8080 (HTTP-Alt)` -> risk **`warn`** if open while `443 (HTTPS)` is closed.
- `22 (SSH)`, `53 (DNS)`, `443 (HTTPS)`, `49000 (TR-064)` -> risk **`info`** if open.

### Security Boundaries
- `validate_local_host()` accepts **only** RFC1918 private, loopback, or link-local IPv4 addresses (rejecting public IPs like `8.8.8.8` with HTTP 400 to prevent SSRF).
- Active `POST /api/router/probe` requires `[web] token` configured + authenticated request + same-origin check + `application/json` + 5 s rate limit (`429 Too Many Requests` with `Retry-After`). A device without a sign-in ("Full access for everyone", *next release*) can probe only the router of the home network; another host in the request is a `403`. Its UPnP probe goes to `[router] upnp_url` when the owner set one.

---

## 7. On-Demand CVE & CISA KEV Lookup (`crates/lw-router/src/cve.rs`, feature `cve`)

**The result is a hint, not a proof.** Known limits ([CVE-ANALYZER.md](CVE-ANALYZER.md) §3):

- The online result is a keyword search. It is not compared with your firmware version: a listed CVE can be corrected in your version, or be about another product.
- NVD gives at most 25 entries, the oldest ones. A new CVE can be missing.
- The CIRCL query gives no result today: linkwatch cannot read the format of the answer.
- An empty result does not mean that the router is safe.

Runs **only** when manually triggered via **Check CVEs** (`POST /api/router/cve`):
1. Requires `[web] token` configured, authenticated caller, same-origin header, JSON body, validated `model` (1–120 ASCII characters), and 5 s rate limit.
2. Uses `rustls` TLS, bounded response limits (`2 MiB` API / `6 MiB` KEV feed, gzip decoding).
3. Normalizes noisy device strings via `normalize_device_query` (strips generic phrases like `"wireless router"`, removes duplicate vendor prefixes, infers common vendors like `tp-link`, `asus`, `mikrotik`, `avm`, `ubiquiti`, `netgear`, `d-link`, `openwrt`) and compares dotted versions via `version_lt`.
4. Fetches and caches CISA Known Exploited Vulnerabilities (`<data_dir>/kev-cache.json`, 24 h TTL).
5. Sends the vendor and the model to `https://vulnerability.circl.lu/api/vulnerability/search/<vendor>/<model>` (when the vendor is given), then to NIST NVD 2.0 (`https://services.nvd.nist.gov/rest/json/cves/2.0?keywordSearch=...`, optionally authenticating with `[router] nvd_api_key`).
6. If online APIs return no hits or are unreachable, falls back cleanly to an optional local offline bundle (`<data_dir>/cve-bundle.json.gz` or `cve-bundle.json`), skipping CVEs patched below the supplied `firmware` version (`affected_below`).
7. Caches normalized results per `(vendor, model, firmware)` for 24 hours in `<data_dir>/cve-cache.json` (up to 64 entries) and tags any matching CISA KEV entry.

---

## 8. Configuration & Security Advisor (`crates/lw-router/src/advice.rs`)

Pure rule engine combining `LiveSnapshot` and cached `RouterAudit` into prioritized recommendations (`critical`, `warn`, `info`, `ok`):

| ID prefix | Trigger condition | Category | Recommended action |
|---|---|---|---|
| `wifi_sec_<if>` | Connected BSS uses `Open` or `WEP` | `security` | Switch to WPA2-PSK (AES) or WPA3-SAE |
| `wifi_tkip_<if>` | Connected BSS advertises `WPA` or `WPA2-TKIP` | `security` | Disable TKIP / WPA1; require AES-CCMP |
| `wifi_wps_<if>` | Connected BSS advertises WPS IE | `security` | Disable WPS to prevent PIN brute-force attacks |
| `port_high_<port>` | Gateway port `21` (FTP) or `23` (Telnet) open | `security` | Disable insecure cleartext service in router admin |
| `port_http_<port>` | Gateway HTTP `80`/`8080` open while `443` closed | `security` | Enable HTTPS router management if supported |
| `wifi_weak_<if>` | Connected RSSI `<= -75 dBm` | `wifi` | Move closer, reposition clear of concrete/bath walls, or wire an AP |
| `wifi_ps_<if>` | Interface `power_save == true` | `wifi` | Disable with `iw dev <if> set power_save off` |
| `wifi_24_overlap_<if>` | 2.4 GHz channel not in `{1, 6, 11}` | `wifi` | Switch to cleanest of `{1, 6, 11}` at 20 MHz |
| `wifi_24_40mhz_<if>` | 2.4 GHz channel width is 40 MHz | `wifi` | Narrow 2.4 GHz width to 20 MHz |
| `wifi_congestion_<if>` | Channel airtime busy `> 60%` & cleaner channel exists | `wifi` | Switch to least-crowded channel observed in scan |
| `router_wan_down` | UPnP `wan_status` != `Connected` | `router` | Inspect ISP cable/fibre/modem side |
| `router_bufferbloat` | UPnP WAN traffic `> 50 Mbit/s` and internet RTT `> 80 ms` | `router` | Enable SQM / Smart Queue Management / QoS shaping |
| `host_throttled` | Observer host reports active throttling/undervoltage | `observer` | Upgrade power supply for reliable telemetry |
| `host_ntp` | `clock_synced == false` | `observer` | Fix NTP so multi-session comparisons align |
| `verdict_<verdict>` | The live verdict is not healthy | `network` | By the layer of the verdict |
| `verdict_host_stalled` | The live verdict can come from a stall of the measuring computer | `observer` | Reduce the load on the computer |
| `verdict_one_path` | Only one path takes part in the live verdict | `network` | Connect a second path |
| `all_clean` | No other item | `wifi` | – |
| `host_temp` | Host CPU temperature `>= 75 °C` (`>= 85 °C` critical) | `observer` | Improve cooling/airflow around observer |

---

## 9. Passive Security Detectors (`crates/lw-security/src/lib.rs`)

Continuous detectors emitting `EventKind::Security` events onto the event stream:
- **`gateway_mac_change`:** detects gateway MAC address changes on an interface or conflicting MACs for the same gateway IP across interfaces.
- **`gateway_group_mac`:** the gateway answered ARP with a multicast or broadcast MAC, which names no device (`medium`; a load balancer in multicast mode can cause this). The MAC is never taken as the MAC of the router. A permanent ARP entry gives no event.
- **`rogue_gateway`:** detects unexpected default gateway or DHCP server transitions within a session.
- **`evil_twin`:** flags unknown OUI MAC prefixes broadcasting an already-known local SSID.
- **`dns_mismatch`:** a public name resolves to a private address (`high`), or two resolvers give disjoint `/16` prefixes in 3 checks in a row (`low`; a CDN can cause this).

These are signs, not proofs: a mesh system or a new router can cause `gateway_mac_change`, `rogue_gateway` and `evil_twin`.

---

## 10. Site Layout Model & Measurement Plan (`crates/lw-site/src/lib.rs`)

Describes physical spaces cleanly in TOML without hard-coded buildings:
- **`[[unit_type]]`**: explicit reusable unit definitions (left/right layouts as separate types in metres, `x` right, `y` down):
  - `rooms`: `{ id, name, rect | poly }` — each room acts as a clickable map region and an observation point `<building>/<unit>/<room>`.
  - `fixed`: non-testable regions such as bathrooms or stairwells.
  - `walls`: line segments `{ from, to, material, thickness_cm? }` where `material` is `concrete`, `brick`, `drywall`, `glass`, or `wood` (rendered with distinct wall weights/styles).
  - `doors`: `{ from, to, swing, kind, label? }` (`interior`, `exit`, `fire`, `balcony`; `left`, `right`, `double`, `sliding`).
  - `points`: named markers (`router`, `ap`, `booster`, `probe`, `other`).
- **`[[building]]`**: stacks units by `floor` and maps unit types; computes vertical floor neighbors (`above`, `below`) for floor-to-floor RF context overlays.
- **RF Obstacle Estimate (`RfPathEstimate`):** `Site::estimate_rf()` finds the nearest `router`/`ap` marker in the building, counts wall crossings along the straight path (`glass` ~2.5 dB, `drywall` ~3 dB, `wood` ~4 dB, `brick` ~9 dB, `concrete` ~14 dB, scaled by `thickness_cm`), adds `15 dB` per floor slab crossed, and surfaces the estimate on room cards in the UI.
- **`[[plan]]`**: target hours (`0 < hours <= 168`) per point; tracks recorded duration (`>= 60 s` sessions count) with statuses `todo`, `partial`, `done`, `active`.

---

## 11. Web UI, Multi-Language Support & HTTP/SSE API (`crates/lw-web/src/`)

### 4 Dashboard Tabs & i18n
1. **Now:** current verdict and path strip, one card per path with sparklines, the current measurement, speed tests, a last-hour timeline, recent incidents and observer notes. The owner also sees **Bad now**: one press (or `linkwatch mark [--note TEXT] [--ago SECONDS]`) marks a bad moment; linkwatch keeps the data around it and the report says what it saw. A view-only guest cannot mark (the API answers `403`). A guest, and a reader without a sign-in, sees no name of a building, unit, room or point, no session label and no note: each place has a neutral id that stays different from the others (`building-1/unit-1/room-2`, `place-1`), and a session id is its time stamp (two sessions of one second also get a random suffix). A free text (the detail of a host alert, the error of a restarted task) can still hold a name of 1 or 2 characters, a common word such as `router` or `room`, another spelling or case of a name, or an address; see [LIMITS.md](LIMITS.md).
2. **Sessions:** **Statistics** (availability per path, outages, blame and worst hours of a day, week, month or all kept data; it sums the daily summaries, so today is "in progress" and shows after its UTC day ends), session list (live or historical), **Session report** (verdict, KPIs, blind spots), `15 m` / `1 h` / `3 h` / `6 h` / `24 h` / `72 h` timeline (losses, GW/Net RTT, RSSI, channel busy, LAN device count), 24 h hourly loss profile, incident cards, findings, event filter, **Export** (Markdown / JSON), **Support report** and comparison of 2–8 sessions.
3. **Map:** building and floor selector, unit floor plan with walls, doors and RF obstacle estimates (`RfPathEstimate`), optional floor above or below, measurement switch with confirmation, plan checklist and **Points table**. The plan needs `[site] file`; without it the points are free text.
4. **Diagnostics:** **Recommendations**, Wi-Fi link details, Wi-Fi environment (scan filters, overlapping-channel spectrum, table with **Security** & **WPS** badges), observer and session, router UPnP telemetry, LAN sweep, observer and security events, and **Router audit & firmware CVEs**.

- **Languages (`EN` / `UA`):** the language selector in the ⋯ menu (`#lang-sel`) switches static labels, tooltips, verdicts, path states, advisor chrome, and RF notes dynamically (`localStorage` key `lw-lang`, auto-detects `navigator.languages` on first visit; see [docs/I18N.md](I18N.md)).
- The header menu also selects the theme (`Auto`, `Light`, `Dark`).
- Interactive `ⓘ` tooltips explain thresholds and causes on hover (desktop), tap (mobile), and `Esc` (close).

### Access page

*(Next release.)* **Access** in the ⋯ menu (`#access`) lets a new device in, refuses it and ends its access. A device with view-only access does not see the page; the service refuses its requests too.

1. The new device opens linkwatch and shows a code. The page lists each waiting device: browser and system, address, network, time. It gets no code from the service.
2. Type the first 4 characters of the code. The page names the one device with this code; only then "Let in" works.
3. "Devices with access" lists each device with its kind and last use, and "Revoke".

What each device can do:

| | Browser on the measuring computer (`sudo linkwatch web open`) | Other device with full access | Device without a sign-in ("everyone") | View only |
|---|---|---|---|---|
| Let in | view only or full access | view only; with home mode on, only at home | no | no |
| Revoke | each other device, "Revoke all", "End old sign-ins" | view-only devices and itself | no | no |
| Turn on home mode or "Full access for everyone", confirm a new router | yes | no | no | no |
| Turn them off | yes | yes | yes | no |
| See the mark and the card of home mode | yes | yes | yes | yes, without the network and without buttons |

How to use home mode and "Full access for everyone": [INSTALL, Home mode](INSTALL.md#home-mode). Their limits: [LIMITS](LIMITS.md#access-to-the-web-ui).

### HTTP & SSE API Summary

With a web token (`[web] token` in the config, else the token file `/etc/linkwatch/web-credentials.toml` that the first install makes; `sudo linkwatch web token` shows it, `--new` replaces it, `--qr` shows a QR code of the sign-in address), a request needs `Authorization: Bearer <token>`, the cookie, or `?token=<token>`. Without them, a page answers `401` with a sign-in page (EN/UK, how to read the token with sudo, a field for it, no data); the API and the app assets answer `401` plain text. `POST /signin` (form, same origin only) and a right `?token=` on a page answer `303` to the same address without the token, with a cookie (`Max-Age` 90 days, `HttpOnly`, `SameSite=Lax`). On an API path `?token=` answers the data. `GET /signin?next=<path>` opens that path of this server after the sign-in (another host gives `/`). A token change ends an open live stream within 2 s. With a bad token file the sign-in page names `sudo linkwatch check`. With `[web] view = "open"`, `GET` requests need no token; every other request still does. Requests served without a token must also pass the `Host` check (IP address, `localhost`, a name without a dot, or `.local`, `.lan`, `.home.arpa`, `.internal`).

| Method | Endpoint | Auth / Guard | Purpose |
|---|---|---|---|
| `GET` | `/api/status` | Token (if set) / Host | Live snapshot: verdict, interfaces, host, UPnP router, LAN |
| `GET` | `/api/limits` | Token (if set) / Host | Thresholds that the web UI colours and tooltips use |
| `GET` | `/api/minutes` | Token (if set) / Host | Time-series minute buckets (`?session=&iface=&hours=\|minutes=`) |
| `GET` | `/api/events` | Token (if set) / Host | Recent live events (`?limit=`) |
| `GET` | `/api/speed` | Token (if set) / Host | Recent speed test runs |
| `GET` | `/api/scan` | Token (if set) / Host | Last Wi-Fi scan report per interface (`security`, `wps`, `pmf`) |
| `GET` | `/api/site` | Token (if set) / Host | Resolved site geometry, walls, doors, points, floor links, RF loss |
| `GET` | `/api/plan` | Token (if set) / Host | Measurement plan progress across all recorded sessions |
| `GET` | `/api/sessions` | Token (if set) / Host | Recorded session index (sessions >= 60 s or current) |
| `GET` | `/api/report` | Token (if set) / Host | Structured analyzer report + incidents (`?session=`) |
| `GET` | `/api/report/export` | Token (if set) / Host | Download full report as Markdown or JSON (`?session=&format=md\|json&lang=en\|uk`; `lang` sets the language of the "Marks" table) |
| `GET` | `/api/compare` | Token (if set) / Host | Compare 2..=8 sessions (`?sessions=a,b&tolerance_s=2.0&format=json\|md`) |
| `GET` | `/api/support-report` | Token (if set) / Host | Redacted support pack (`?sessions=a,b&audience=isp\|landlord\|admin&lang=en\|uk&redact=standard\|strict\|none&format=json\|text\|md\|html&tolerance_s=2.0&evidence=0\|1`); `evidence=1` adds samples and events to the evidence time line; without `redact`, `isp` and `landlord` get `strict` and `admin` gets `standard`; `standard` shows IP addresses, Wi-Fi names, the name of the computer and the names of the points; `redact=none` needs the token |
| `GET` | `/api/sessions/{id}/summary` | Token (if set) / Host | Stored or computed session summary |
| `GET` | `/api/sessions/{id}/events` | Token (if set) / Host | Historical session events (`?limit=`) |
| `GET` | `/api/live` | Token (if set) / Host | SSE stream of real-time `Envelope` records |
| `GET` | `/api/control` | Token (if set) / Host | Check if UI control is enabled + known points; for an owner also `undo` *(next release)*: if a new measurement needs no question here (at home), and the one that waits or how the last one ended |
| `POST` | `/api/control/session` | Token required + SameOrigin + JSON + 10 s limit | Switch measurement session `{point?, label?, note?}`. *Next release:* with `"undo": true` at home the answer is 202 and the switch starts after 5 s, not at home 409; with or without `undo` 409 while another switch waits or starts |
| `POST` | `/api/control/cancel` | Token required + SameOrigin + JSON | *(Next release.)* Cancel the new measurement that waits `{"id": <from the answer>}`; 409 when it has started |
| `GET` | `/api/router/audit` | Token (if set) / Host | The result of the last probe. It sends nothing to the network |
| `POST` | `/api/router/probe` | Token required + SameOrigin + JSON + 5 s limit | Active adapter probe `{adapter?, host?, username?, password?, community?}` |
| `POST` | `/api/router/cve` | Token required + SameOrigin + JSON + 5 s limit | Manual CVE/KEV lookup `{vendor?, model, firmware?}` |
| `GET` | `/api/home` | Sign-in required, also with `view = "open"` | *(Next release.)* State of home mode for this request (`off`, `home`, `router_changed`, `away`, `unknown`) and `everyone` (true: each device on the home network has full access); with full access also the saved home, the networks of now with the reason why one cannot be a home, and the offer to save |
| `POST` | `/api/home` | Token required + SameOrigin + JSON | *(Next release.)* Only on the measuring computer: `{"on": true, "seen": "<hash of the offer>"}`, `{"everyone": true, "seen": "<hash of the saved home>"}` and `{"decline": true}`; `{"on": false}` and `{"everyone": false}` with full access; 409 when the network changed |
| `GET` | `/api/advice` | Token (if set) / Host | Evaluated config & security recommendations |
| `GET` | `/api/stats` | Token (if set) / Host | Statistics from the daily summaries (`?period=day\|week\|month\|all&end=YYYY-MM-DD`) |
| `GET` | `/api/sessions/{id}/evidence` | Token (if set) / Host | Evidence bundles of a session; `/evidence/{key}` gives one |
| `GET` | `/api/marks` | Token (if set) / Host | Marks of a session (`?session=`); the note only with full access |
| `POST` | `/api/mark` | Token required + SameOrigin + JSON + 10 s limit | Mark "bad now" `{note?, ago_s?}` |
| `GET` | `/api/level` | Token (if set) / Host | Evidence level in force and its end |
| `POST` | `/api/level` | Token required + SameOrigin + JSON | `{"hours": N}` sets `deep`, `{"off": true}` ends it |
| `POST` | `/api/start-check` | Token required + SameOrigin + JSON + 30 s limit | Run the start check again |

The routes `/api/pair*`, `/api/credentials*` and `/api/host/link` are for the web UI and the `web` commands.

---

## 12. CLI, Offline Analysis & Storage Format

### Subcommands

The list of commands and options: [README, CLI Usage](../README.md#cli-usage). More about some of them:

- `check` examines: the right to scan (`CAP_NET_ADMIN`), physical interfaces, ARP sysctls (`arp_ignore`, `arp_announce`, `rp_filter`), Wi-Fi power save, clock sync, disk space, web port, web token file, alert settings, the admin ports of the router, and UPnP (when enabled). `--deep` adds timer jitter, loopback RTT, CPU and IO pressure, and the path proof.
- `run` continues an unfinished session that is less than 12 h old, with the same point, label, note and measurement settings. `--new-session` starts a new one.
- `mark`: the running service accepts the mark within 5 s.
- `calibrate` writes `<data_dir>/calibration.json`.
- `analyze` also gives: modem T3/T4 lines of the router log beside the outages, results per band, delay under load against idle delay, and patterns by hour.
- `compare` checks that the sessions are of the same network, and separates outages at the same time (within `--tolerance-s`) from faults of one room.

### Pushes and digest

- **Optional `ntfy` Alerts (`[alerts]`):** Non-blocking HTTP/HTTPS POST notifications (plain text, no JSON webhook) on sustained outage verdicts (`>= min_outage_s`), recovery back to `all_ok`, and security detector events (`security_events = true`), bounded by per-key cooldown (`cooldown_s`). A push never shows a MAC address or a non-public IPv4 address (they read `<mac>` and `<private address>`); the full text stays in the event record and the web UI.
- **Optional digest (`[alerts] digest = "weekly"|"monthly"`, default `off`):** one short ntfy push per period with the numbers of the Statistics view (Monday 08:00 local time for the 7 days before; the 1st for the month before). It needs `enabled = true` and a `webhook_url`. It never shows the note of a mark.

### Session Files (`<data_dir>/<session>/`)

The list of files: [README, Session Data Layout](../README.md#session-data-layout). Also:

- `daily/` — one summary per UTC day; the Statistics view reads it.
- `addr_salt` — the random salt of the public address hash (only with `targets.stun`; mode 0600; never in the API, a support pack or an evidence bundle).
- Old day `.jsonl` files are background-compressed to `.jsonl.gz` (`[storage] compress_old = true`), with disk-pressure degradation below `min_free_bytes` and `critical_free_bytes`.
- Retention (`[storage.retention]`, [ADR 0013](adr/0013-continuous-mode-retention-and-daily-summaries.md)): the package configuration deletes day files older than 30 days, and the oldest days above 1 GiB. The code default is off. Today, yesterday and the days of an open incident stay. Daily summaries stay (task 0860).

What linkwatch cannot see: [LIMITS.md](LIMITS.md).
