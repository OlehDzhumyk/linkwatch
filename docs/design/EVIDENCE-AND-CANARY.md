# Evidence collection and the canary journey (design 0417)

Status: built. Tasks: 0418 to 0429 and 0431 to 0435 (the gaps G1 to G12 and G14 to G18 of section 4). Not built: G13, the Raspberry Pi image (0430, blocked).
Round 3, 2026-12-08; the owner answered the questions of round 1 (section 6). The text below describes the state before these tasks. It is history; section 7 (the levels) is kept.
Task: [tasks/done/0417-design-evidence-and-canary.md](../../tasks/done/0417-design-evidence-and-canary.md).

Owner frame (2026-12-08): first finish 0224 and 0414. Then focus on two things:
(1) collect all data that can help to find where a connection fails;
(2) make the path easy, from the download to daily use as an "internet canary".
The analyzer is frozen: layer verdict, attribution, honest `inconclusive`. No new `Verdict`,
no new cause names, no new cause values before 1.0. Raw evidence helps the person when the
verdict is `inconclusive`. The first person is a technical home user.

**Canary** (owner 2026-12-08) is the name of the always-on observation mode, not an evidence
level. It answers one question: "is the problem on my phone, on the router, or did the internet
really go away (or is it on my side)?", and it records when the problem happened and how long it
lasted. The answer is trustworthy because the canary host itself is known to be well configured.
The evidence levels are `basic`, `diagnose` and `deep` (section 7.2); no level is called canary.

Rules that apply to every item below:

- Pure Rust, no subprocesses, explicit timeouts (AGENTS.md).
- Linux-only calls stay in `lw-sense` and `lw-check`. A missing signal is unknown, never good
  ([ARCHITECTURE.md](../ARCHITECTURE.md) 3.4).
- The measuring host must not be loaded. Event sources are better than polls. No analysis runs in
  the tick loop.
- The repository is public. The support pack is redacted. Log text is redacted at write time.
- The session format changes only by adding ([CONTRACTS.md](../CONTRACTS.md) "Session format").

## 1. Data-source inventory

Today the session has 260 field paths (`testdata/compat/session-fields.txt`). Readers today:
`crates/lw-sense/src/{link.rs,counters.rs,host.rs,lan.rs,resolvers.rs,clock.rs,probe/,wifi/}`
and the preflight in `crates/lw-check/src/host.rs`.

Columns: **Proves** = which layer or observer fault the source can show.
**Cost** = CPU on the host and disk per day (estimates; each collector task measures them).
**Privacy** = what private data the source can hold, and the redaction.
**Perm** = permission. The unit today has `CAP_NET_ADMIN` only, `PrivateDevices=yes`,
`ProtectKernelLogs=yes`, `RestrictAddressFamilies=AF_INET AF_INET6 AF_NETLINK AF_UNIX`
(`deploy/linkwatch.service`). **Port.** = portability (macOS, Windows).
**State** = collected, partial, check only, no, or the task that adds it.

### 1.1 Network sources

| # | Source | Proves | Cost | Privacy and redaction | Perm | Port. | State |
|---|---|---|---|---|---|---|---|
| N1 | ICMP, TCP, DNS probes per path (gateway, ISP hop, internet, DNS) | each layer of each path, every 1 s | about 140 MB/day for the whole session (INSTALL: 1 GB/week) | LAN and public addresses; pack masks LAN addresses | ping group sysctl | partly (0404-0408) | collected |
| N2 | DNS per resolver class and answer class | router DNS vs provider DNS vs all | same query rate | resolver addresses; mask LAN | none | yes | in flight (0224) |
| N3 | `/sys/class/net/<if>/` `carrier`, `operstate`, `statistics/{rx,tx}_bytes,packets` | link layer, own traffic (H4), packet rate (H16) | 1 s read | none | none | macOS `getifaddrs`, Windows IP Helper | collected |
| N4 | `/sys/class/net/<if>/` `carrier_changes`, `carrier_up_count`, `carrier_down_count`, `statistics/{rx,tx}_{errors,dropped}`, `rx_crc_errors`, `speed`, `duplex` | link flap, bad cable or NIC (H9) vs router | 10 s read; < 1 MB/day | none | none | partly | check only; 0422 |
| N5 | rtnetlink events: `RTNLGRP_LINK`, `IPV4_IFADDR`, `IPV4_ROUTE`, `NEIGH` (and IPv6 groups) | exact time (ms) of carrier loss, address loss (DHCP expiry), default route change, gateway neighbour `FAILED` | event driven; < 100 KB/day | LAN addresses, gateway MAC; store roles (`self`, `gateway`), hash MAC per session | none (read-only multicast) | macOS route socket, Windows `NotifyIpInterfaceChange` | no; 0421 |
| N6 | ethtool netlink: link modes, extended link state, PHY stats, EEE | cable and PHY fault | 60 s; < 1 MB/day | none | none for GET | no | no (0221, after 1.0) |
| N7 | ethtool cable test | cable pair fault and distance | active, stops the link for seconds | none | `CAP_NET_ADMIN` | no | no (0229, `check --deep` only) |
| N8 | nl80211 station dump: signal, bitrates, retries, failed, beacon loss | Wi-Fi layer quality | collected | BSSID; pack masks | none | CoreWLAN, WlanAPI | collected |
| N9 | nl80211 station details: MCS, NSS, expected throughput, ACK signal, `inactive_ms` | radio vs router on one path; soft driver reset (H2) | same read | none | none | partly | no (0223) |
| N10 | nl80211 MLME events: connect, roam, disconnect, deauth, disassoc, conn failed, channel switch, reason code | who ended the association (AP, local, timeout) | event driven | BSSID | none | partly | collected (`wifi/mlme.rs`) |
| N11 | nl80211 scan trigger and scan results events (any process) | own or other scan made a stall (H6) | event driven | neighbour SSIDs | none | no | no (0220) |
| N12 | nl80211 `REG_CHANGE` and survey | country change, channel load | survey collected | none | none | no | partial |
| N13 | DHCP lease files: systemd-networkd `/run/systemd/netif/leases/<ifindex>`; NetworkManager internal client; dhclient; dhcpcd | lease start and expiry, server change (router reboot), DNS from the lease (provider class for N2) | stat 10 s, read on change; < 50 KB/day | LAN addresses, host name, domain; store roles and times, drop host name and domain | file read; some managers keep 0600 files | no | partial (networkd server only, `link.rs:293`); 0425 |
| N14 | `resolv.conf`, systemd-resolved per-link files | DNS config change (VPN, manager) at a known time | mtime 10 s | resolver addresses | none | partly | partial (read at start, `resolvers.rs`) |
| N15 | Network manager signals on D-Bus (state and reason codes) | who changed the link | event driven | SSID; store codes only | D-Bus system bus; wpa_supplicant and iwd: group `netdev` (bus policy), a manual opt-in only (section 6, answer 10) | no | collected (0426): NetworkManager, wpa_supplicant, iwd, networkd; `not_seen` per source |
| N16 | `/proc/net/snmp`, `/proc/net/netstat`: ICMP in errors, TCP retransmits, UDP receive buffer errors | host socket drops (observer) vs network loss | 10 s; < 1 MB/day | none | none | no | no; 0422 |
| N17 | ICMP errors on probe sockets (`IP_RECVERR`): unreachable codes | router has no WAN route vs packet lost | in the probe | router address | none | partly | partial (ISP hop discovery only) |
| N18 | Per-hop trace on an incident, Path MTU probe | where beyond the router loss starts | at most 36 packets per trace, once per 300 s per path | public hop addresses; private hops stored as `private` | ping group | partly | no (0226) |
| N19 | Public address and CGNAT (0225), HTTP timing and captive portal (0231) | WAN reconnect; portal | low rate | public address: hash in the pack | none | yes | no |
| N20 | Packet headers (`AF_PACKET`) | full truth of each packet | high CPU and disk | very high | `CAP_NET_RAW` | no | rejected (owner 2026-12-08: no packet capture) |
| N21 | Router or modem logs and counters | the router's own view | adapters frozen (ARCHITECTURE 3.5) | high | router credentials | yes | rejected for 1.0 (0233, 0234) |

### 1.2 Observer (measuring host) sources

| # | Source | Proves | Cost | Privacy and redaction | Perm | Port. | State |
|---|---|---|---|---|---|---|---|
| H1 | `/proc/stat`, `/proc/loadavg`, `/proc/meminfo`, disk free | host load | 10 s | none | none | yes | collected |
| H2 | hwmon and thermal zones, Pi `get_throttled` | heat, undervoltage | 10 s | none | none | partly | collected |
| H3 | chrony command port, timesyncd marker, `CLOCK_BOOTTIME` vs monotonic | clock sync, clock jump, suspend | 10 s | none | none | partly | collected |
| H4 | `ifindex` per tick | driver reset with a new index, adapter gone | 1 s | none | none | partly | collected (`link.rs` `IfindexWatch`) |
| H5 | Wi-Fi power save (nl80211) | latency spoiled | 10 s | none | none | partly | collected |
| H6 | `/proc/pressure/{cpu,io,memory}` (PSI) | host stall that load average hides | 10 s; < 1 MB/day | none | none | no | check only; 0422 |
| H7 | `/proc/net/softnet_stat`, `/proc/vmstat` (`oom_kill`, `pswpin`, `pswpout`) | receive overload, OOM kill, swap stall | 10 s | none | none | no | no; 0422 |
| H8 | Kernel log through `/dev/kmsg` | firmware restart, USB reset, transmit timeout, OOM | event driven | high (free text) | `CAP_SYSLOG`; unit must drop `ProtectKernelLogs` and `PrivateDevices` | no | rejected: H14 reads the same kernel lines from the journal without these changes |
| H9 | Kernel uevents (`NETLINK_KOBJECT_UEVENT`): USB and net add, remove, bind, unbind | adapter reset or re-plug with exact time (H3) | event driven | USB serial: store subsystem, action, driver only | none | no | no; 0424 |
| H10 | rfkill state (`/sys/class/rfkill/*/{soft,hard}`) | radio switched off | 10 s | none | none | no | check only; 0424 |
| H11 | `/sys/class/power_supply/*/online` and `status`; cpufreq; thermal throttle counters | battery mode, power profile, CPU throttle (H12) | 10 s | none | none | partly | no; 0424 (takes 0219 collection) |
| H12 | PCIe bus error counters, USB runtime power status | bus errors of the Wi-Fi card, autosuspend (H3, H20) | 60 s | none | none | no | check only (power control); 0424 |
| H13 | VPN and tunnel interfaces, default route through a tunnel | VPN distorts RTT and DNS (H7) | 10 s | interface names only | none | partly | check only; 0424 (collection only) |
| H14 | systemd journal: kernel transport (`_TRANSPORT=kernel`) and an allow-list of units (NetworkManager, wpa_supplicant, iwd, systemd-networkd, dhcpcd, dhclient) | firmware restart with the same `ifindex` (H2), USB reset (H3), transmit timeout, OOM; who changed the link, supplicant disconnect reason, DHCP renew failure | read from the tail, bounded entries per poll, 10 s poll on a blocking thread with a timeout; template hits only, < 200 KB/day | very high: SSIDs, BSSIDs, connection names, host names, LAN addresses. Template id and typed fields only; never a raw line on disk | `SupplementaryGroups=systemd-journal`; `ProtectKernelLogs=yes` and `PrivateDevices=yes` stay | no (macOS unified log, Windows event log after 1.0) | no; 0423 (owner 2026-12-08) |

### 1.3 What the inventory says

1. The largest blind spots are short (< 1 s) link and address events (N5), driver or firmware
   restarts with the same `ifindex` (H14, H9, N9), and who changed the link (H14).
2. Most new sources are event driven or 10 s reads of `/proc` and `/sys`. Their cost is small
   next to the 1 s probes. N7 and N18 are active and need a trigger. N20 is rejected.
3. Free text (H14) is the main privacy risk. The reader keeps a fixed template list. It writes a
   template id and typed fields (driver, interface, reason code). It never writes a line.
4. Each new fact is an observation, stored as an event detail. Periodic data (the counters of
   0422, N4, N16, H6, H7) is not an event: it is its own `Record` (`Record::Counters`, `host`
   stream), not an `EventKind`. Only a change that has a time (0421, 0425) is an `EventKind`. A driver or firmware reset fact
   can raise the existing `driver_reset` host alert with no cause value (the field is optional
   today). Existing observer rules carry the attribution. No new `Verdict`, cause name or
   `HostAlertCause` value.

## 2. Incident evidence bundle

### 2.1 What and when

A bundle is one file per incident with the raw facts around it. Owner 2026-12-08: kernel log,
network service journal and the raw sample window. It also exists for a person's mark
("bad now", section 3, step 6) and for each `inconclusive` finding.

- Window: from 120 s before the onset to 60 s after the end. For an incident longer than 10 min:
  the first 10 min and the last 2 min at full rate, the middle as 1 min aggregates.
- Content (core, owner):
  1. Samples of every path in the window (copied, so that day-file retention does not remove them).
  2. Journal template hits in the window (kernel transport and the unit allow-list, 0423).
  3. Events in the window: verdict and state changes, MLME, link, host alerts, notes.
  4. The verdict, attribution and masking reasons of the incident, as the report gives them.
  5. "Not seen": each source that was unknown in the window (no permission, not Linux,
     not configured). A missing source is listed, never treated as good.
- Content (extra, when the collector exists): rtnetlink events (0421), counters (0422),
  sentinels (0424), lease changes (0425), a snapshot of addresses, routes, gateway neighbour
  state and station details at the onset and at the end.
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

- At write time. A log source gives a template id plus typed fields. No raw line is stored.
- MACs are hashed per session (as `lan.rs` does). LAN addresses become roles (`self`, `gateway`,
  `lan`). Host name, domain, connection name and USB serial are not stored.
- SSID and BSSID are already in the session. The support pack masks them with the existing
  redaction rules (`crates/lw-support-report`).

### 2.4 How a person reads it

- Web UI: the incident row in Sessions opens an "Evidence" panel: a per-second strip per path and
  layer, event markers, the log facts, and the "not seen" list.
- CLI: `linkwatch evidence <session> [<incident>] [--format text|json]`.
- Support pack: audience `admin` gets the bundles of the listed incidents. Audiences `isp` and
  `landlord` get a short time line per incident (start, end, layer per path) and, for log facts,
  only the template id and the time. `--evidence` adds samples and events for any audience, but
  for `isp` and `landlord` it adds no log field beyond the template id and the time.

### 2.5 How it helps when the verdict is `inconclusive`

1. It shows the facts per layer in time order, so a person or an expert can judge.
2. It names the masking reason and the missing sources, and the next step (add a cable, turn off
   power save, run a second probe).
3. It never adds a cause name. The verdict stays `inconclusive`.

## 3. The person journey

The first person is a technical home user (owner 2026-12-08): the person can use a terminal and
`dpkg`, but does not know the project.

### 3.0 The canary question at the centre

Every step below leads to one screen that answers, for now and for each past outage:

1. **Where:** my device or Wi-Fi, the router, or the internet (line or beyond); or the measuring
   host itself. The words come from the existing layer verdict and attribution; nothing new.
2. **When and how long:** start time and duration of each outage.
3. **Can I trust it:** the canary health mark (0435). Live (Now view, alerts) it uses live facts
   only: the readiness level recorded at start is `GO` or `GO WITH CAVEATS`
   (`crates/lw-check/src/readiness.rs`), the tick is not host-stalled (`LiveVerdict::host_stalled`),
   and no live host alert is open. The report and statistics surfaces also need Observer Trust
   not `polluted`; the tick never computes it. When the canary is not healthy, the screen says
   "canary not healthy", names the reason, and does not blame the network.

The Now view (0270), the alert text (0420) and the statistics view (0429) show the same three
parts. One rule makes the mark (0435); the surfaces only format it.

| Step | Today (files) | Friction | Change |
|---|---|---|---|
| 1. Find | `README.md`: badges, then router security, CVE and a long feature matrix | The canary message ("is it me or the internet") is not first. No screenshot | First screen: one sentence, one screenshot of Now, 3 install steps, then details (0418) |
| 2. Download | GitHub release: `.deb` and `.tar.gz` for amd64 and arm64, `SHA256SUMS.txt` (`docs/INSTALL.md` §2) | The person must know the CPU type. No package repository | `dpkg --print-architecture` and one copy line per type (0418). `.rpm` is 0406. A ready Raspberry Pi image comes after 1.0 (0430) |
| 3. Install | `dpkg -i`; user, config, sysctl file; service enabled, not started (`docs/INSTALL.md` §3). Today without `[[interfaces]]` all physical interfaces are monitored, and the UI listens on `127.0.0.1:8080` (`packaging/linkwatch.toml:8`, `:19`) | A hand-made web token; a manual start. On a headless host (a Pi) the person must also edit `listen` to open the UI from a phone | A token is made on the first start and kept in the data dir; `linkwatch url` prints the link (0419). The `listen` edit stays for a headless host; `linkwatch url` says which line to change |
| 4. Check | `sudo -u linkwatch linkwatch --config /etc/linkwatch/linkwatch.toml check` (§5); readiness block (`docs/ADVISOR.md`) | Long command; result only in the terminal | The service runs the check at start; the web UI shows it in a first-run card with the `fix:` lines (0419) |
| 5. First result | `analyze` Markdown after one night (§6-7); Now view is live | No useful sentence for hours | A first-run card after 15 min: baseline per path in plain words, and "watching" (0419, spec of 0270) |
| 6. Canary (daily use) | Service always on (`Restart=always`, `MemoryMax=256M`); `[alerts]` webhook or ntfy for outages of 60 s or more, cooldown 300 s (`crates/lw-run/src/tick/outage_alert.rs`) | Alert text is a code (`wifi_problem`), English only, no blame. Alerts reach only a webhook. No statistics over days. No way to mark "bad now" | Alerts: web UI and ntfy only (owner). Alert text with the headline and blame, EN and UK, and the same alert in the web UI (0420). A statistics view of the canary question (where, when, how long, trusted or not) per day, week, month and longer (0429); an opt-in push digest, off by default. A "bad now" mark (0428). Now headline answers the canary question with the health mark (0270, 0435) |
| 7. Long term | Sessions grow without limit (R4: about 30 days); upgrade by `dpkg -i` keeps the session (§9) | No retention; no record beyond the data | Retention (0326) keeps daily summaries after day files go, so the statistics view covers months; bundles outlive day files (0427); no update check over the network (offline rule); the README says how to follow releases |

### 3.1 Wi-Fi not connected at first

linkwatch never joins a Wi-Fi network and never handles a Wi-Fi password: the OS does.
Facts in the code: the nl80211 commands are `GET_*`, `TRIGGER_SCAN` and multicast events
(`crates/lw-sense/src/wifi/nl80211.rs:5-31`); `CMD_CONNECT` is only parsed as an event
(`wifi/mlme.rs:88`). The lab host had its Wi-Fi joined at OS level before the install.

Cases: an Ethernet-only install, a headless board, Wi-Fi added later. Today:

- `check` (`crates/lw-check/src/preflight_wifi.rs:10-35`): when the station read fails, it gives
  `WARN wifi <name>` with the raw error and the fix "Wi-Fi statistics will be missing". It does
  not say "not connected" and gives no OS step.
- The run resolves the interfaces once at start (`crates/lw-run/src/lib.rs:168-174`, called at
  `:209`, kept in `Process.ifaces`, `:179`). In auto mode `link::list_candidates`
  (`crates/lw-sense/src/link.rs:86`) takes every interface with a `device` link, joined or not.
  So a Wi-Fi interface that exists at start and joins later is picked up (its link state is read
  every tick). An interface that appears after the start (a USB adapter plugged later, a late
  driver) is not picked up until a restart. A configured name is kept and recovers when it
  appears (FAILURE-SCENARIOS E6).

1.0 change (0434): `check` and the web UI say "Wi-Fi path not connected" and show the OS step
(examples with a placeholder network name: `nmcli device wifi connect "<network>" --ask`, a
netplan `wifis:` block). The run adds a new physical interface that appears later, with no
restart and no config edit. Check and UI label a path that never had a link "not connected"
(the availability rule stays with 0261). Hard case: a host whose only adapter comes later. Today
the run stops on an empty list (`crates/lw-run/src/lib.rs:210`) and `Restart=always` loops; new,
it starts with zero paths, waits, and `check` says "no network interface to monitor yet".
After 1.0: first-boot Wi-Fi setup in the Pi image (0430).

### 3.2 Source of the alert text (no analysis in the tick)

The outage alert has a `LiveVerdict` only (`outage_alert.rs:25`). `verdict::headline` needs a
`Report` (`crates/lw-core/src/verdict/mod.rs:95`). The alert text comes from
one live-only rule in `verdict` that makes the headline from a `LiveVerdict` alone.
`Basis::headline` (`mod.rs:139`) uses the same rule for its live part, so the report and the alert
say the same words. The web cache is not used: lw-web depends on lw-run, and the cache fills only
when the report tab opens. The tick never starts an analysis.

## 4. Gaps against today, ranked by value for the person

| Rank | Gap | Size | Risk | Task | 1.0 |
|---|---|---|---|---|---|
| G1 | README and INSTALL first screen | s | low (docs) | 0418 | yes |
| G2 | First run: token on first start, `linkwatch url`, check card, baseline card | l | medium: install behaviour, token handling | 0419 | yes |
| G3 | Alert text with headline and blame (EN, UK); the same alert in the web UI | s | low: live-only rule, no analysis | 0420 | yes |
| G4 | "Bad now" mark (UI, CLI, API) | s | low | 0428 | yes |
| G5 | Incident evidence bundle: ADR, writer, budget, readers (UI, CLI, pack) | l | medium: disk budget, pack privacy | 0427 | yes |
| G6 | rtnetlink event listener | m | low: read-only multicast | 0421 | yes |
| G7 | Counters during the run: N4, N16, H6, H7 | m | low | 0422 | yes |
| G8 | Journal reader (kernel transport and network units), template hits only | l | medium: own parser, privacy of free text | 0423 | yes |
| G9 | Observer sentinels: uevents, rfkill, power supply, CPU throttle, PCIe bus errors, VPN state | m | low | 0424 | yes |
| G10 | DHCP lease reader and lease change event | s | low | 0425 | yes |
| G11 | Statistics view of the canary question (day, week, month, longer); opt-in push digest | m | low: needs daily summaries of 0326 | 0429 | yes |
| G12 | Network manager reasons over D-Bus | m | medium: new dependency | 0426 | done (after 1.0) |
| G13 | Ready Raspberry Pi image | m | medium: image build and signing | 0430 | after 1.0 |
| G14 | Evidence levels basic, diagnose, deep (section 7.2) | m | medium: unit drop-in, time limit | 0431 | yes |
| G15 | Escalation advisor rules (section 7.3) | m | low: reads existing blinds | 0432 | yes |
| G16 | Scenario playbooks and the "I have this problem" entry (section 7.4) | m | low | 0433 | yes |
| G17 | Wi-Fi path not connected: OS step in check and UI; hot-add of a new interface (section 3.1) | m | medium: changes the interface list of the run | 0434 | yes |
| G18 | Canary health mark next to every answer (section 3.0) | m | low: existing facts, one rule | 0435 | yes |

Each code task names one user-visible test that fails on master. Each collector task gives the
compat entries for its new fields, a fake source for tests (no device in CI), a "not seen" entry
when its source is missing, and its measured cost (CPU per hour, bytes per day).

### 4.1 Files: ownership and parallel work

Rule (docs/process/coordinator.md): two parallel agents never own the same file.

1. Each collector owns its new files only:

   | Task | Own files |
   |---|---|
   | 0421 | `crates/lw-sense/src/rtnl_events.rs`, `crates/lw-run/src/rtnl_task.rs`, `crates/lw-model/src/model/rtnl_event.rs` |
   | 0422 | `crates/lw-sense/src/run_counters/**`, `crates/lw-run/src/counters_task.rs`, `crates/lw-model/src/model/run_counters.rs`, `crates/lw-check/src/host.rs` |
   | 0423 | `crates/lw-sense/src/journal/**`, `crates/lw-run/src/journal_task.rs`, `crates/lw-model/src/model/log_fact.rs`, `deploy/linkwatch.service` |
   | 0424 | `crates/lw-sense/src/sentinels/**`, `crates/lw-run/src/sentinels_task.rs`, `crates/lw-model/src/model/sentinels.rs` |
   | 0425 | `crates/lw-sense/src/lease/**`, `crates/lw-sense/src/link.rs`, `crates/lw-run/src/lease_task.rs`, `crates/lw-model/src/model/lease.rs` |

2. Shared files are append-only. A task adds lines; it never changes or moves other lines.
   Registration files: `crates/lw-sense/src/lib.rs`, `crates/lw-core/src/lib.rs`,
   `crates/lw-core/src/verdict/mod.rs`, the `lib.rs` of lw-check, lw-config, lw-store and
   lw-session, `src/cli/mod.rs` (`enum Command`), `crates/lw-run/src/lib.rs` (`mod` lines), `crates/lw-run/src/session_run.rs` (one spawn line in `spawn_tasks`).
   Model: `crates/lw-model/src/model.rs` (one `mod`, one `pub use`, new variants last in
   `enum EventKind`), `crates/lw-model/src/model/observer_samples.rs` (new optional fields at the
   end). Also `crates/lw-config/src/config.rs` (new optional keys at the end; 0326 too),
   `testdata/compat/session-fields.txt`, `CHANGELOG.md`, `src/web/ui/src/api/` (generated).
   Every task that lists these files has the same append-only line. Merge order: by task id. The
   later branch rebases and resolves only these added lines. 0261 owns only
   `crates/lw-run/src/summary.rs` and `summary/` in lw-run.
3. The web UI (`src/web/ui/**`, `crates/lw-web/src/**`, committed `dist`) is one chain, never
   parallel: 0420, 0270, 0419, 0434, 0435, 0427, 0261, 0376, 0403, 0429, 0428, 0432, 0433 (in this
   order). 0434 is the one task that changes `crates/lw-run/src/lib.rs` beyond appending; no other
   task owns that file while it runs (0423 waits for it).
   `docs/INSTALL.md` and `deploy/**`: 0418, then 0419, then 0423, then 0431.

Parallel sets (after 0224 and 0414). Inside a wave, UI tasks run one after another:

1. Wave A: 0418, 0420, 0421, 0422, 0425, 0326 (ADR with bundle budget and daily summaries), and
   step 1 of 0423 (the journal parser check, a note only).
2. Wave B: 0424 (after 0422); UI chain 0270, then 0419.
3. Wave C: 0423 (after 0434); UI chain 0434, 0435, 0427 (after 0326 and 0423), 0261, 0376, 0403.
4. Wave D: 0431 (after 0423), 0228, 0226 (collection part), 0152; UI chain 0429, 0428.
5. Wave E: UI chain 0432, 0433.
6. Last: 0244 on the copied session, then the release candidate.

## 5. Queue re-plan (held tasks)

| Task | Decision | Reason |
|---|---|---|
| 0403 arch review 14 follow-ups | keep for 1.0 | Small; one user-visible web line (0313 f2). Not parallel with a UI task |
| 0226 trace on incident, PMTU | change | Keep the trace collection for 1.0 as bundle content (after 0427). Move the verdict refinement stage and the PMTU probe after 1.0: the analyzer is frozen |
| 0228 IPv6 probing | keep for 1.0 (owner O2 b) | Drop its dependency on 0226. Start after 0421, which gives the IPv6 address events |
| 0261 list vs report availability | keep for 1.0 | RELEASE-1.0 A5; a person sees two numbers. Its owner decision (items 1, 2) stays open |
| 0297 review 7 small fixes | move after 1.0, one item merged | Its first item (null availability for an unmeasured session) goes into 0261. The rest are cleanups (RELEASE-1.0 §8) |
| 0376 pack recipient field | keep for 1.0 | Removes a UI rule from the pack dialog (S2) |
| 0377 UI dBm from API | change | Take the "copy stays plus parity test" option: no format change |
| 0152 tests for handled scenarios | keep for 1.0 | RELEASE-1.0 A6. Run batch 1 (A14 lease change, E6 re-plug) after 0421 and 0425 |
| 0326 continuous mode retention | keep for 1.0, change | The base of daily canary use. Its ADR also fixes the bundle budget and retention, and daily summaries that outlive day files (for 0429) |
| 0270 one problem and next step | keep for 1.0, change | Its spec also covers "is it me or the internet" and the first-run card of 0419 |
| 0244 RC on the copied session | keep for 1.0 | RELEASE-1.0 D4. Run it last, to show that the new streams change no verdict |
| 0133 release 0.14.0 | change | Release 0.14.0 after 0224 and 0414, before the new collectors. Clean its stale dependency list. A `1.0.0-rc.1` task comes later (O6) |

Touched outside the held list (the coordinator moves them; no edit here):
0219: its collection (power source, VPN state) goes into 0424; its core rule (`PowerChange`
suspect, masking) moves after 1.0. The sysfs part of 0221 goes into 0422; its ethtool part stays
after 1.0. 0220 and 0223 stay. 0230 keeps the DHCP timing; 0425 gives it the lease data.

## 6. Owner answers (2026-12-08)

1. Analyzer frozen: no new `Verdict`, no new cause names before 1.0.
2. Evidence per incident: kernel log, network service journal (NetworkManager, wpa_supplicant,
   DHCP client) and the raw sample window. No packet capture.
3. Alerts: web UI and ntfy push only. No other channel.
4. Summary: not in alerts. A canary statistics view in the web UI per day, week, month and longer
   (availability, outages, blame, worst hours, change against the previous period). An opt-in
   push digest is allowed, off by default.
5. Person: technical home user first. A ready Raspberry Pi image after 1.0.
6. "All possible data" stays the goal: 0421, 0422, 0424, 0425 (and 0423) are in 1.0.
7. Canary is the always-on observation mode, not an evidence level. It answers "phone, router or
   internet (or my side)", when and how long, and shows its own health next to the answer.
8. Router access is its own opt-in step (section 7.5).
9. linkwatch never handles the Wi-Fi password; the journey covers Wi-Fi that is not joined at
   first (section 3.1).
10. Group `netdev` (task 0534), owner decision 2026-12-22: option a. The package and the service do not
   add the user `linkwatch` to it. The guide has the command, with the risk. Reason: on Debian 12 a
   member can make wpa_supplicant write files as root (Debian bug 1148985), and no report uses the
   codes yet. Rejected, option b: the install adds the user, and the guide names the risk. Also
   rejected: `SupplementaryGroups=netdev` in the unit (systemd does not start a unit that names a
   group that does not exist, as on Fedora). Without the group the source is `not_seen`
   (`permission`): unknown, never good.

Open question:

1. **Journal access (0423).**
   a) Recommended: `SupplementaryGroups=systemd-journal` in the unit. `ProtectKernelLogs=yes`
      and `PrivateDevices=yes` stay. The reader keeps template hits only.
   b) No journal. Kernel facts come only from uevents (0424) and station details (0223).
   Answer: option a (section 6; [evidence-levels.md](evidence-levels.md) section 1).
   Reason for a: it is the owner's evidence choice with no new capability. The cost: the group
   can read the logs of every service; the template list limits what linkwatch stores.

## 7. Evidence levels and the escalation advisor

Owner idea (2026-12-08): settings with different degrees of invasiveness, and an advisor that
says "start simple; if the problem stays, raise the level". Goal: prepared steps for about 90 %
of home scenarios.

### 7.1 What exists today (reuse, no second advisor)

- Readiness advisor: [ADVISOR.md](../ADVISOR.md), `crates/lw-check/src/readiness.rs` (`assess`,
  codes, `GO` / `GO WITH CAVEATS` / `NO-GO`), run-time edges (`host_alert` start and clear),
  `[advisor] accept` (`crates/lw-config/src/config.rs:208`).
- Config advisor: `crates/lw-router/src/advice.rs` (`evaluate`, `/api/advice`). It is a frozen
  extension. Escalation does not go there.
- Measurement `profile` light, standard, detailed (`crates/lw-config/src/config.rs:12`, `:32`).
  It sets the rate only, not the invasiveness.
- Blind spots of a report: `Blind` and `BlindCause` (`crates/lw-core/src/analyze/attribution.rs:143`,
  `:170`), `blinds` in the session summary (`analyze/stages/summary.rs:29`).
- Scenario lists: [DEPLOYMENT-SCENARIOS.md](../DEPLOYMENT-SCENARIOS.md) (deploy only) and
  [FAILURE-SCENARIOS.md](../FAILURE-SCENARIOS.md) (rows A1-F7).

### 7.2 Evidence levels

One key `[evidence] level`, separate from `profile`. A level is defined by permission, privacy
and load. Change against the coordinator proposal: every source that needs no permission, holds
no free text and costs little is in `basic` (leases and sentinels too). Reason: "all possible data"
stays the default, and `diagnose` then means exactly one thing: the journal group.

| Level | Reads | Permission | Privacy | Load | How set |
|---|---|---|---|---|---|
| `basic` (default) | probes, link, Wi-Fi, rtnetlink (0421), counters (0422), sentinels (0424), leases (0425), sample window bundles | none beyond today | no free text | today plus < 1 % CPU (to measure) | default |
| `diagnose` | `basic` plus the journal reader (0423, template hits only) | `systemd-journal` group (a unit drop-in) | template ids and typed fields from logs | journal poll, 10 s | `sudo linkwatch level diagnose`: writes the config key and the drop-in, then tells the person to restart the service. The web UI shows this command; it cannot write as root |
| `deep` | `diagnose` (or `basic`) plus profile `detailed`, trace on an incident (0226 collection), scans more often | as the level below | as the level below | higher; time-limited | web UI (token) or `linkwatch level deep --hours 48`; a runtime file in the data dir with an end time; at the end it returns to the configured level by itself |

Replaced: `deep` does not change the profile keys ([evidence-levels.md](evidence-levels.md) section 2, rule 2).

Rules:

1. The session records the level and each level change as events (additive).
2. A level whose permission is missing is "set, not met": `check` reports it, and each missing
   source is "not seen" (unknown, never good).
3. `deep` has a maximum duration (proposal: 72 h) and a minimum free disk. The Now view shows the end time.

### 7.3 Escalation advisor (extends the readiness advisor)

One new phase in ADVISOR.md: "after incidents". One rule type, one place
(`crates/lw-core/src/advisor/escalate.rs`, a pure function of the report; check, web and run call it):

- When at least N incidents (proposal: 3) in 7 days end `inconclusive` with a `BlindCause` that a
  higher level or a physical step removes, the advisor suggests that step: the level or the
  action, for how long, and what it will read.
- Steps in order: free physical steps first (add a cable path: existing `no_wired_path`; turn off
  power save: existing `wifi_power_save`), then `diagnose`, then `deep` for 48 h, then a second point or a
  pack for the router admin.
- Same rules as today: said once, shows its evidence (the incidents and the blind), can be
  accepted (`[advisor] accept = ["escalate_diagnose"]`). New codes only for the new steps:
  `escalate_diagnose`, `escalate_deep`.
- It names no cause and changes no verdict. It reads the existing blinds only.

### 7.4 Scenario playbooks

About 10 symptoms. Each gives the steps level by level, the physical action, and when to send the
pack (audience). A new file `docs/PLAYBOOKS.md` holds the text; the web UI entry "I have this
problem" shows the same steps with the current state (level, cable path, readiness).

| # | Symptom | Rows | Start (`basic`) | Physical step | Raise to | Send the pack when |
|---|---|---|---|---|---|---|
| P1 | Wi-Fi drops in the evening | A1, A2, A12, A13, B2 | `basic`, one night | add a cable path; check power save | `diagnose` (supplicant reasons) | Wi-Fi verdict with a clean observer: `landlord` or router admin; never `isp` |
| P2 | Whole internet down at night | A3, A4, A5, B6, B7 | `basic` | cable path to the router | `deep` for 48 h (trace) | line or upstream verdict on both paths: `isp` |
| P3 | Slow in the evening | A8, A9, B8 | `basic` with speed tests | stop large downloads on the host | `deep` (trace) | evening congestion beyond the router: `isp` |
| P4 | Only one device has problems | A17, A18, B1 | `basic` on that room | measure next to that device; compare points | `diagnose` (driver facts) | none until a second point agrees |
| P5 | Problems after a router reboot | A3, A11, A14 | `basic` | none | `diagnose` (DHCP, leases) | router fault: router admin |
| P6 | Video calls stutter | A1, A9, A10, B9 | `basic`, profile `detailed` | cable path | `deep` for 48 h | per verdict, as P1 or P3 |
| P7 | Names do not resolve | A6, C7 | `basic` (DNS classes, 0224) | none | none | provider DNS class fails: `isp`; router class: router admin |
| P8 | Dispute with the ISP or the landlord | A2-A5 | `basic` for 7 days | cable path; clean observer | `deep` for 48 h before the call | readiness of the pack is not `Low` |
| P9 | The measuring host itself is unstable | B1-B6, B11 | `check --deep` | mains power, other adapter | `diagnose` (kernel facts) | never: fix the host first |
| P10 | Roaming between access points | A10, A13 | `basic` | none | `diagnose` | Wi-Fi verdict: router admin |

Honest limit: the "about 90 %" claim is not measured. Only the fault lab
([FAULT-LAB.md](../FAULT-LAB.md), after 1.0) can score it against known faults.

### 7.5 Router access (own opt-in step, not a level)

Router access needs router credentials or a router protocol, so it is a separate opt-in step.
It is not one of the evidence levels.

- Today: the `lw-router` extension and the `router-audit` feature (README "Cargo features").
  Read-only UPnP IGD telemetry without credentials is off by default (`[router] enabled = false`);
  the person turns it on with `enabled = true`
  (`examples/linkwatch.toml:146-153`): WAN status, uptime, WAN counters
  (`crates/lw-model/src/model/observer_samples.rs:42-79`, `wan_down`). The adapters that need
  credentials (SNMP, TR-064, OpenWrt, MikroTik) run only on a manual `POST /api/router/probe`;
  the credentials live in RAM for that call only (docs/FEATURES.md §1).
- What it adds to the canary question: the router's own WAN state and uptime separate "the
  router lost its WAN" and "the router rebooted" from "the internet beyond the line went away".
- Credential risk: a stored router admin password on an always-on host is a high-value secret;
  router APIs differ by vendor; the repository must name no router model.
- Recommendation: after 1.0 (0233, 0234), except what `router-audit` already does. For 1.0 the
  playbooks (P2, P5) may suggest the existing UPnP telemetry, which needs no credentials. No new task.

### 7.6 Tasks and order

| Task | Size | Depends | Owned files (no collision with wave A) |
|---|---|---|---|
| 0431 evidence levels | m | 0423 | `crates/lw-config/src/evidence.rs` (new; one append-only field in the config struct), `src/cli/level.rs`, `crates/lw-check/src/evidence_level.rs`, `deploy/linkwatch.service.d/**`, `crates/lw-run/src/level_task.rs` |
| 0432 escalation advisor | m | 0431, 0427 | `crates/lw-core/src/advisor/**` (new), `crates/lw-check/src/readiness.rs`, `docs/ADVISOR.md` |
| 0433 playbooks | m | 0432 | `docs/PLAYBOOKS.md`, the web UI entry (UI chain, after 0428) |

The UI chain and the `docs/INSTALL.md` chain of section 4.1 include these tasks.
