# Evidence collection and the canary journey (design 0417)

Status: draft for the owner, 2026-12-08. Docs only. No code before the owner says yes.
Task: [tasks/0417-design-evidence-and-canary.md](../../tasks/0417-design-evidence-and-canary.md).

Owner frame (2026-12-08): first finish 0224 and 0414. Then focus on two things:
(1) collect all data that can help to find where a connection fails;
(2) make the path easy, from the download to daily use as an "internet canary".
The analyzer is frozen: layer verdict, attribution, honest `inconclusive`. No new cause names
before 1.0. Raw evidence helps the person when the verdict is `inconclusive`.

Rules that apply to every item below:

- Pure Rust, no subprocesses, explicit timeouts (AGENTS.md).
- Linux-only calls stay in `lw-sense` and `lw-check`. A missing signal is unknown, never good
  ([ARCHITECTURE.md](../ARCHITECTURE.md) 3.4).
- The measuring host must not be loaded. Event sources are better than polls.
- The repository is public. The support pack is redacted.
- The session format changes only by adding ([CONTRACTS.md](../CONTRACTS.md) "Session format").

## 1. Data-source inventory

Today the session has 260 field paths (`testdata/compat/session-fields.txt`). Readers today:
`crates/lw-sense/src/{link.rs,counters.rs,host.rs,lan.rs,resolvers.rs,clock.rs,probe/,wifi/}`
and the preflight in `crates/lw-check/src/host.rs`.

Columns: **Proves** = which layer or observer fault the source can show.
**Cost** = CPU on the host and disk per day (estimates; not measured).
**Privacy** = what private data the source can hold, and the redaction.
**Perm** = permission. The unit today has `CAP_NET_ADMIN` only, `PrivateDevices=yes`,
`ProtectKernelLogs=yes`, `RestrictAddressFamilies=AF_INET AF_INET6 AF_NETLINK AF_UNIX`
(`deploy/linkwatch.service`). **Port.** = portability (macOS, Windows).
**State** = collected, partial, check only, or no.

### 1.1 Network sources

| # | Source | Proves | Cost | Privacy and redaction | Perm | Port. | State |
|---|---|---|---|---|---|---|---|
| N1 | ICMP, TCP, DNS probes per path (gateway, ISP hop, internet, DNS) | each layer of each path, every 1 s | collected; about 140 MB/day for the whole session (INSTALL: 1 GB/week) | LAN and public addresses; pack masks LAN addresses | ping group sysctl | partly (0404-0408) | collected |
| N2 | DNS per resolver class and answer class | router DNS vs provider DNS vs all | same query rate | resolver addresses; mask LAN | none | yes | in flight (0224) |
| N3 | `/sys/class/net/<if>/` `carrier`, `operstate`, `statistics/{rx,tx}_bytes,packets` | link layer, own traffic (H4), packet rate (H16) | 1 s read, no extra disk | none | none | macOS `getifaddrs`, Windows IP Helper | collected |
| N4 | `/sys/class/net/<if>/` `carrier_changes`, `carrier_up_count`, `carrier_down_count`, `statistics/{rx,tx}_{errors,dropped}`, `rx_crc_errors`, `speed`, `duplex` | link flap, bad cable or NIC (H9) vs router | 10 s read; < 1 MB/day | none | none | partly | check only |
| N5 | rtnetlink events: `RTNLGRP_LINK`, `IPV4_IFADDR`, `IPV4_ROUTE`, `NEIGH` (and IPv6 groups) | exact time (ms) of carrier loss, address loss (DHCP expiry), default route change, gateway neighbour `FAILED` | event driven, about 0 CPU; < 100 KB/day | LAN addresses, gateway MAC; store roles (`self`, `gateway`), hash MAC per session | none (read-only multicast) | macOS route socket, Windows `NotifyIpInterfaceChange` | no (sysfs is read once per tick) |
| N6 | ethtool netlink: link modes, link state with extended state (no cable, autoneg failure), PHY stats, EEE | cable and PHY fault as observer or home LAN | 60 s; < 1 MB/day | none | none for GET | no | no (0221) |
| N7 | ethtool cable test | cable pair fault and distance | active, stops the link for seconds | none | `CAP_NET_ADMIN` | no | no (0229, `check --deep` only) |
| N8 | nl80211 station dump: signal, bitrates, retries, failed, beacon loss | Wi-Fi layer quality | collected | BSSID; pack masks | none | CoreWLAN, WlanAPI | collected |
| N9 | nl80211 station details: MCS, NSS, expected throughput, ACK signal, `inactive_ms`, rx drop misc | radio vs router on one path; soft driver reset (H2) | same read | none | none | partly | no (0223) |
| N10 | nl80211 MLME events: connect, roam, disconnect, deauth, disassoc, conn failed, channel switch, reason code | who ended the association (AP, local, timeout) | event driven | BSSID | none | partly | collected (`wifi/mlme.rs`) |
| N11 | nl80211 scan trigger and scan results events (any process) | own or other scan made a stall (H6) | event driven | neighbour SSIDs; already stored by own scans | none | no | no (0220) |
| N12 | nl80211 `REG_CHANGE` and survey | country change, channel load | survey collected; reg event no | none | none | no | partial |
| N13 | DHCP lease files: systemd-networkd `/run/systemd/netif/leases/<ifindex>`; NetworkManager internal client lease files; dhclient and dhcpcd lease files | lease start and expiry, renew failure, server change (router reboot), DNS from the lease (provider class for N2) | stat 10 s, read on change; < 50 KB/day | LAN addresses, host name, domain; store roles and times, drop host name and domain | file read; some managers keep 0600 files | no | partial (networkd server address only, `link.rs:293`) |
| N14 | `resolv.conf`, systemd-resolved per-link files | DNS config change (VPN, manager) at a known time | mtime 10 s | resolver addresses | none | partly | partial (read at start, `resolvers.rs`) |
| N15 | Network manager signals on D-Bus: NetworkManager device state and reason, wpa_supplicant or iwd disconnect reason, systemd-networkd link state | who changed the link: manager, supplicant, user (observer) vs AP (network) | event driven | SSID, BSSID; store reason codes and states only | D-Bus system bus (`AF_UNIX`); policy may limit some properties | no | no |
| N16 | `/proc/net/snmp`, `/proc/net/netstat`: ICMP in errors, TCP retransmits, UDP receive buffer errors, checksum errors | host socket drops (observer) vs network loss | 10 s; < 1 MB/day | none | none | no | no |
| N17 | ICMP errors on probe sockets (`IP_RECVERR`): unreachable codes from the router | router has no WAN route vs packet lost | in the probe | router address | none | partly | partial (ISP hop discovery only) |
| N18 | Per-hop trace on an incident, Path MTU probe | where beyond the router loss starts | at most 36 packets per trace, once per 300 s per path | public hop addresses; private hops stored as `private` | ping group | partly | no (0226) |
| N19 | Public address and CGNAT (0225), HTTP timing and captive portal (0231) | WAN reconnect; portal | low rate | public address: hash in the pack | none | yes | no |
| N20 | Packet headers (`AF_PACKET`) | full truth of each packet | high CPU and disk | very high | `CAP_NET_RAW` | no | rejected: cost and privacy |
| N21 | Router or modem logs and counters | the router's own view | adapters frozen (ARCHITECTURE 3.5) | high | router credentials | yes | rejected for 1.0 (0233, 0234) |

### 1.2 Observer (measuring host) sources

| # | Source | Proves | Cost | Privacy and redaction | Perm | Port. | State |
|---|---|---|---|---|---|---|---|
| H1 | `/proc/stat`, `/proc/loadavg`, `/proc/meminfo`, disk free | host load (observer) | 10 s | none | none | yes | collected |
| H2 | hwmon and thermal zones, Pi `get_throttled` | heat, undervoltage (observer) | 10 s | none | none | partly | collected |
| H3 | chrony command port, timesyncd marker, `CLOCK_BOOTTIME` vs monotonic | clock sync, clock jump, suspend | 10 s | none | none | partly | collected |
| H4 | `ifindex` per tick | driver reset with a new index, adapter gone | 1 s | none | none | partly | collected (`link.rs` `IfindexWatch`) |
| H5 | Wi-Fi power save (nl80211) | latency spoiled (observer) | 10 s | none | none | partly | collected |
| H6 | `/proc/pressure/{cpu,io,memory}` (PSI) | host stall that load average hides (H1 of HOST-ISOLATION) | 10 s; < 1 MB/day | none | none | no | check only (`check --deep`) |
| H7 | `/proc/net/softnet_stat`, `/proc/vmstat` (`oom_kill`, `pswpin`, `pswpout`) | receive overload, OOM kill, swap stall (observer) | 10 s | none | none | no | no |
| H8 | Kernel log `/dev/kmsg` | firmware restart with the same `ifindex` (H2), USB reset or disconnect (H3), `NETDEV WATCHDOG` transmit timeout, PCIe bus errors, OOM | event driven; keep only matched lines, < 200 KB/day | high: MACs, SSIDs, serial numbers, host names in free text. Store a template id and typed fields, never the raw line in the pack | `CAP_SYSLOG` (Debian `dmesg_restrict=1`); unit must drop `ProtectKernelLogs` and `PrivateDevices` (or allow `/dev/kmsg` read) | no (macOS unified log, Windows event log: after 1.0) | no |
| H9 | Kernel uevents (`NETLINK_KOBJECT_UEVENT`): USB and net add, remove, bind, unbind | adapter reset or re-plug with exact time (H3) | event driven | USB serial: store subsystem, action, driver only | none | no | no |
| H10 | rfkill state (`/sys/class/rfkill/*/{soft,hard}`) | radio switched off (observer) | 10 s | none | none | no | check only |
| H11 | `/sys/class/power_supply/*/online` and `status`; cpufreq current and max; thermal throttle counters | battery mode, power profile, CPU throttle (H12) | 10 s | none | none | partly | no (0219) |
| H12 | PCIe bus error counters, USB runtime power status | bus errors of the Wi-Fi card, autosuspend (H3, H20) | 60 s | none | none | no | check only (power control) |
| H13 | Conntrack fill, VPN and tunnel interfaces, two managers, random MAC | observer faults found before the run | at start | none | none | no | check only |
| H14 | Journal of network services (NetworkManager, wpa_supplicant, DHCP client) | same as N15, plus free-text reasons | file read; journal format parser needed | very high: all services of the host | group `systemd-journal` (reads every service log) | no | rejected: N15 gives the structured part with less privacy risk |

### 1.3 What the inventory says

1. The largest blind spots are short (< 1 s) link and address events (N5), driver or firmware
   restarts with the same `ifindex` (H8, H9, N9), and who changed the link (N15).
2. Most new sources are event driven or 10 s reads of `/proc` and `/sys`. Their cost is small
   next to the 1 s probes. N7, N18 and N20 are active or heavy and need a trigger or are rejected.
3. Free text (H8, H14) is the main privacy risk. The design stores typed fields from a fixed
   template list, not raw lines.
4. Each new fact is an observation. It can feed the existing observer path (for example a
   `driver_reset` host alert with a new `cause` value). It makes no new `Verdict` or cause name.

## 2. Incident evidence bundle

### 2.1 What and when

A bundle is one file per incident with the raw facts around it. It also exists for a
person's mark ("it is bad now", section 3, step 6) and for each `inconclusive` finding.

- Window: from 120 s before the onset to 60 s after the end. For an incident longer than 10 min:
  the first 10 min and the last 2 min at full rate, the middle as 1 min aggregates.
- Content:
  1. Samples of every path in the window (copied, so that day-file retention does not remove them).
  2. Events in the window: verdict and state changes, MLME, link, host alerts, notes.
  3. New event streams in the window: rtnetlink (N5), uevents (H9), kernel template hits (H8),
     manager state and reason (N15), lease changes (N13).
  4. A snapshot at the onset and at the end: addresses and routes per path, gateway neighbour
     state, station details, survey of the current channel, counters of N4, N16, H6, H7.
  5. The verdict, attribution and masking reasons of the incident, as the report gives them.
  6. "Not seen": each source that was unknown in the window (no permission, not Linux,
     not configured). A missing source is listed, never treated as good.
- File: `<session>/evidence/<incident-key>.json.gz`, with a format version. It changes only by
  adding. One index file lists the bundles.

### 2.2 Budget and retention

| Item | Limit | Reason |
|---|---|---|
| One bundle | 64 KB compressed (target) | a 12 min window at 1 s for 2 paths is about 1,500 sample lines |
| Bundles per day | 5 MB; after that, keep the bundles of network-caused incidents first | a bad night must not fill the disk |
| All bundles | share of the retention budget of 0326 (proposal: 10 %) | one budget for the data dir |
| Retention | bundles outlive day files (proposal: 180 days) | the long-term memory of a canary is its incidents |
| Write | after the incident closes plus 60 s, in the storage task | no work in the tick loop |

### 2.3 Redaction

- Typed fields only. Free text from the kernel log or managers becomes a template id plus typed
  fields (driver name, interface, reason code).
- MACs are hashed per session (as `lan.rs` does). LAN addresses become roles (`self`, `gateway`,
  `lan`). Host name, domain and USB serial are not stored.
- SSID and BSSID are already in the session. The support pack masks them with the existing
  redaction rules (`crates/lw-support-report`).

### 2.4 How a person reads it

- Web UI: the incident row in Sessions opens an "Evidence" panel: a per-second strip per path and
  layer, event markers, the observer facts, and the "not seen" list.
- CLI: `linkwatch evidence <session> [<incident>] [--format text|json]`.
- Support pack: audience `admin` gets the bundles of the listed incidents. Audiences `isp` and
  `landlord` get a short time line per incident only (start, end, layer per path, observer facts
  yes or no). `--evidence` adds the full bundles for any audience.

### 2.5 How it helps when the verdict is `inconclusive`

1. It shows the facts per layer in time order, so a person or an expert can judge.
2. It names the masking reason and the missing sources, and the next step (add a cable, turn off
   power save, run a second probe).
3. It never adds a cause name. The verdict stays `inconclusive`.

## 3. The person journey

| Step | Today (files) | Friction | Change |
|---|---|---|---|
| 1. Find | `README.md`: badges, then router security, CVE and a long feature matrix | The canary message ("is it me or the internet") is not first. No screenshot | First screen: one sentence, one screenshot of Now, 3 install steps, then details (G1) |
| 2. Download | GitHub release: `.deb` and `.tar.gz` for amd64 and arm64, `SHA256SUMS.txt` (`docs/INSTALL.md` §2) | The person must know the CPU type. No package repository | Give `dpkg --print-architecture` and one copy line per type (G1). `.rpm` is 0406 |
| 3. Install | `dpkg -i`; user, config, sysctl file; service enabled, not started (`docs/INSTALL.md` §3) | Config edit with `nano`, interface names from `ip link`, a hand-made web token, then a manual start | Zero-edit start: interfaces are found already (no `[[interfaces]]`); default point name; a token is made on the first start and kept in the data dir; `linkwatch url` prints the link (G2, owner question 3) |
| 4. Check | `sudo -u linkwatch linkwatch --config /etc/linkwatch/linkwatch.toml check` (§5); readiness block (`docs/ADVISOR.md`) | Long command; result only in the terminal | The service runs the check at start; the web UI shows it in a first-run card with the `fix:` lines (G2) |
| 5. First result | `analyze` Markdown after one night (§6-7); Now view is live | No useful sentence for hours | A first-run card after 15 min: baseline per path in plain words, and "watching" (G2, with 0270) |
| 6. Daily canary | Service always on (`Restart=always`, `MemoryMax=256M`); `[alerts]` webhook or ntfy for outages of 60 s or more, security events, cooldown 300 s (`crates/lw-run/src/tick/outage_alert.rs`) | Alert text gives a code (`wifi_problem`), English only, no "you or the internet". No daily or weekly summary. No way to mark "bad now" | Alert text with the headline and blame (G3). A daily and weekly digest by the same notifier, and a "Today" card (G3). A "bad now" mark in the UI and CLI makes a bundle (G4). Now headline answers "is it me or the internet" (0270) |
| 7. Long term | Sessions grow without limit (R4: about 30 days); upgrade by `dpkg -i` keeps the session (§9) | No retention; no record beyond the data | Retention (0326); bundles outlive day files (G5); monthly digest line; no update check over the network (offline rule), the README says how to watch releases |

## 4. Gaps against today, ranked by value for the person

| Rank | Gap | Size | Risk | Task |
|---|---|---|---|---|
| G1 | README and INSTALL first screen for a canary user | s | low (docs only) | 0418 |
| G2 | First run without config edits: token on first start, `linkwatch url`, check result and baseline card in the UI | m | medium: install behaviour, token handling (security review) | 0419 |
| G3 | Alert text with headline and blame, EN and UK; daily and weekly digest; "Today" card | m | low: uses the existing notifier and report | 0420 |
| G4 | "Bad now" mark (UI, CLI, API) makes a note event and a bundle | s | low; needs G5 | 0428 |
| G5 | Incident evidence bundle: format, writer, budget, reader in UI, CLI and pack | m | medium: disk budget, privacy of the pack (ADR first) | 0427 |
| G6 | rtnetlink event listener (link, address, route, neighbour) with ms time | m | low: read-only multicast, no permission | 0421 |
| G7 | Counters during the run: N4, N16, H6, H7 at 10 s | s | low; takes the sysfs part of 0221 | 0422 |
| G8 | Kernel log reader with a fixed template list, feeding `driver_reset` and other host alerts | m | medium: new capability, privacy of free text (owner question 2) | 0423 |
| G9 | Observer sentinels during the run: uevents (H9), rfkill (H10), power supply and CPU throttle (H11, merges 0219), PCIe bus errors (H12) | m | low | 0424 |
| G10 | DHCP lease reader for networkd, NetworkManager, dhclient, dhcpcd (N13); lease change event | s | low; feeds N2 provider class | 0425 |
| G11 | Network manager reasons over D-Bus (N15) | m | medium: a pure Rust D-Bus crate is needed (check its maturity first) | 0426 |

Notes:

- Ranks G1-G4 serve the person directly. G5 is the base of the evidence work. G6-G11 add
  facts to the bundle and to the observer path.
- Each collector task (G6-G11) must give: the 1.0 compat entry for its new fields, a fake source
  for tests (no device needed in CI), and a line in the "not seen" list when the source is missing.
- Each collector task must measure its cost on the CI host (CPU per hour, bytes per day) and
  write the number in its result.

## 5. Queue re-plan (held tasks)

| Task | Decision | Reason |
|---|---|---|
| 0403 arch review 14 follow-ups | keep for 1.0 | Small; docs and one user-visible web line (0313 f2). Do it in a wave that touches the files |
| 0226 trace on incident, PMTU | change | Keep the trace collection for 1.0 as bundle content (after G5). Move the verdict refinement stage and the PMTU probe after 1.0: the analyzer is frozen |
| 0228 IPv6 probing | keep for 1.0 (owner O2 b) | Change: drop its dependency on 0226; IPv6 probes do not need the trace. Start after G6, which gives the IPv6 address events |
| 0261 list vs report availability | keep for 1.0 | RELEASE-1.0 A5; a person sees two numbers. Its owner decision (items 1, 2) stays open |
| 0297 review 7 small fixes | move after 1.0, one item merged | Its first item (null availability for an unmeasured session) goes into 0261. The rest are cleanups (RELEASE-1.0 §8) |
| 0376 pack recipient field | keep for 1.0 | Removes a UI rule from the pack dialog (S2). Small |
| 0377 UI dBm from API | change | Take the "copy stays plus parity test" option: no format change, smaller |
| 0152 tests for handled scenarios | keep for 1.0 | RELEASE-1.0 A6. Run batch 1 (A14 lease change, E6 interface re-plug) after G6 and G10, so the tests use the new events |
| 0326 continuous mode retention | keep for 1.0 | The base of daily canary use. Change: its ADR also fixes the bundle budget and the bundle retention (G5 depends on it) |
| 0270 one problem and next step | keep for 1.0, change | Its first-screen spec also covers the canary glance: the Now headline answers "is it me or the internet"; first-run card of G2 uses the same spec |
| 0244 RC on the copied session | keep for 1.0 | RELEASE-1.0 D4. Run it after the collector tasks, to show that the new streams change no verdict |
| 0133 release 0.14.0 | change | Release 0.14.0 after 0224 and 0414, before the new collectors, so the journey work has a current download. Clean its stale dependency list. A new task for `1.0.0-rc.1` comes later (O6) |

Not in the held list, but touched by this design (no edit here; the coordinator decides):
0219 merges into G9; the sysfs part of 0221 goes into G7, its ethtool part stays after 1.0;
0220 and 0223 stay (soft driver reset uses G8 and G9 facts); 0230 keeps the DHCP timing,
G10 gives it the lease data.

Proposed order after 0224 and 0414:

1. Wave A (no new permission): G1, G3, G6, G7, 0326 (ADR with bundle budget).
2. Wave B: G5, G2, G10, 0270 spec.
3. Wave C: G4, G9, G8 (after owner question 2), 0261, 0376, 0403.
4. Wave D: 0228, 0226 (collection part), 0152, then 0244 and the release candidate.
5. G11 when its crate check passes; else after 1.0.

## 6. Owner questions

1. **Which new collectors are in 1.0?** (O1 of 2026-12-06 said none; the focus of 2026-12-08
   is collection.)
   a) Recommended: G6, G7, G8, G9, G10 in 1.0; G11 after 1.0 unless its crate check is clean.
   b) G6 and G7 only (no new permission, smallest risk).
   c) All, also G11.
   Reason for a: these give the facts that the bundle needs and close the observer gaps H2 and H3.
   G11 needs a new dependency of unknown quality.
2. **Kernel log access (G8).**
   a) Recommended: add `CAP_SYSLOG`; replace `PrivateDevices=yes` with `DevicePolicy=closed`
      and `DeviceAllow=/dev/kmsg r`; drop `ProtectKernelLogs=yes`. Store template hits only.
   b) No kernel log. Use uevents (G9) and station details (0223) only. H2 stays partly blind.
   c) Read the kernel lines from the journal with group `systemd-journal`. This gives access to
      the logs of every service, and needs a journal file parser.
   Reason for a: the smallest access that shows firmware restarts; the template list limits
   what is stored.
3. **First start of the package (G2).**
   a) Recommended: the package starts the service on the first install. The web UI listens on
      `127.0.0.1` until the person sets `listen`. A token is made on the first start, kept in the
      data dir (mode 0600), and `linkwatch url` prints the link with the token.
   b) Keep today: enabled, not started; the person writes the token.
   Reason for a: the person gets a first result without an edit; nothing opens to the LAN
   without a config change.
