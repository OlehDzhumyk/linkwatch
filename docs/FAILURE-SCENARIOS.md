# Failure scenarios

What can go wrong during a multi-night measurement, what linkwatch should do, and where it
stands today. Status: **tested** (automated test exists), **handled** (code path exists, no
automated test), **partial**, **missing**. Updated as fixes land.

The status is the first word of the last cell. Each row that is not **partial** needs a test whose
name starts with `fs_<letter><nn>_` (`fs_a05_...` for A5). So a new row starts as **partial** (no
test yet) or **tested**. **handled** and **missing** describe a part of a row, after its first status.
`tools/check-scenarios.py` checks this in CI. It also fails on an unknown status, on a row that it
cannot read (number of cells, id) and on an id that is there twice.

Two goals for every row:
1. the monitor keeps running and keeps writing usable data;
2. the report does not blame the network for something the observer did, and vice versa.

## A. The network under test (must be detected and attributed correctly)

| ID | Scenario | Expected behaviour | Status |
|---|---|---|---|
| A1 | Wi-Fi drops 1–2 s ("freezes for a moment") | each lost probe in samples; micro-drop in report; no state flapping | tested (classify, analyze) |
| A2 | Wi-Fi down for minutes, cable fine | `wifi_problem` verdict and episode cause | tested |
| A3 | Router reboots | both paths LinkDown/NoIp/LanDown, DHCP renew, `router_problem`; recovery recorded | tested (`verdict`) |
| A4 | DOCSIS line loss (T3/T4 timeouts, resync) | both paths fail beyond router, `line_problem` (`upstream_problem` when the ISP hop never answers); router log matched | tested (cause), handled (log match) |
| A5 | ISP core/internet beyond first hop down | `internet_problem` | tested (verdict) |
| A6 | DNS only broken | `dns` verdict (2+ failed queries) | tested (verdict) |
| A7 | Router ignores or rate-limits ICMP | path counts as up when TCP/internet answer | tested |
| A8 | Evening congestion (high RTT, low speed, no loss) | Degraded state; hourly profile; evening speed finding | tested (degraded), handled (report) |
| A9 | Bufferbloat: latency rises only under load | RTT during speed test recorded, excluded from Degraded, reported; saturation by one host can induce RTT spikes/stalls on sibling observers and load-coincident micro-drops on the testing host, so episodes during `speedtest_active` must be distinguished from unprovoked idle line outages | tested (`is_load_provoked`, `load_incidents`, `support_report`) |
| A10 | Client roams to an extender/booster with the same SSID | `roam` event at once from nl80211 `CMD_ROAM` or `CMD_CONNECT` to another AP (the station poll is the fallback, one event per roam; a poll event carries its window from the last poll, and the analysis matches the window; a connect without the AP address, as in a Wi-Fi 7 MLO connect, leaves it to the poll), context on episodes, roam count finding | tested (wifi, analyze) |
| A11 | Router changes channel (auto channel, DFS radar on 5 GHz) | `channel_change` event (nl80211 multicast at once, polling as the fallback; one event per change; the new AP's channel after a roam is no channel change); only a change with an exact time is AP-side evidence; a change that only the poll saw gives the `channel_switch` hint line, not AP evidence | tested (wifi, analyze) |
| A12 | Co-channel interference from neighbours | scan shows same-channel networks; busy %; Wi-Fi retry rate delta | tested (retry rate in analyze) |
| A13 | AP deauthenticates the client (reason code) | `wifi_disconnect` event with reason and initiator (`by_ap`) | tested (parser + analyze) |
| A14 | DHCP lease change / IP change mid-run | `link_change` event, probes follow new address | tested (`tick`) |
| A15 | Gateway MAC changes (router swap, ARP spoofing) | `security` event (`gateway_mac_change`) | tested (security) |
| A16 | Second DHCP server / rogue gateway | `security` event (`rogue_gateway`) | tested (security) |
| A17 | 2.4 GHz vs 5 GHz behave differently | per-band statistics in `analyze`; multi-adapter context; `compare` | tested (analyze, compare) |
| A18 | Problem only in some rooms | `compare` with network fingerprint matching & ±tol time alignment | tested (compare) |

## B. The observer (must not be mistaken for the network)

> Extended host-isolation, hardware calibration, and self-check scenarios (`H1`–`H43`): see [HOST-ISOLATION-SCENARIOS.md](HOST-ISOLATION-SCENARIOS.md).

| ID | Scenario | Expected behaviour | Status |
|---|---|---|---|
| B1 | Wi-Fi driver/firmware reset on the observer | `driver_reset` alert (the interface goes away or its `ifindex` changes, read every tick: the alert has the time of the first tick that saw it), observer origin. `cause: gone` (exact time) is a cause only up to 1.5 ticks after the start (the next tick stamps it); `index_change`, `other` and old alerts without a cause up to max(5 s, 1.5 ticks) (tasks 0334, 0335). A restart with the same `ifindex` (H2, task 0220): a new `/sys/class/devcoredump` entry of the device gives `driver_reset` (detail `devcoredump`, Wi-Fi poll every 2 s); weak signs (carrier changed and connected time back near 0 with the same AP and no AP disconnect, timeout or roam in the 15 s before; `rx_packets` back) give `driver_reset_soft`, collect only until the analyzer reads it (0220 part b) | tested (link, tick, analyze, reset_watch) |
| B2 | Power-save of the observer's Wi-Fi adds latency | `power_save` read via nl80211, `HostAlert`, `check` & UI & report warning | tested (wifi, host, analyze) |
| B3 | Raspberry Pi undervoltage / thermal throttling | `host` stream + `HostAlert`, lower Observer Trust. Near an outage it is a weak host suspect that explains at most 15 s; the incident is excluded from network totals only when host effects cover 80 % or more of it and nothing contradicts them | tested (host, analyze) |
| B4 | CPU starvation: tick loop late | `overrun` flag (late start, long tick, or an RTT above the probe timeout); observer origin when late ticks (with other host effects) cover 80 % or more of the outage and nothing contradicts them; stalled loop stops watchdog | tested (analyze) |
| B5 | Out of memory | `host` `low_memory` alert + systemd `MemoryMax`, restart, gap recorded. Near an outage the alert is a weak host suspect for at most 15 s. The alert comes once: later outages with full memory get no suspect (H29) | tested (host, analyze) |
| B6 | Host suspends | `suspend_gap` event (more than 2 s). It explains the recovery after the resume, at most 30 s. A longer outage is a network incident. A suspend of 2 s or less gives no event (H35) | tested (analyze) |
| B7 | Power cut / hard reboot | next start records `gap_s` from heartbeat and `prev_boot_id` | tested (store) |
| B8 | Observer's own speed test saturates the link | samples flagged `speedtest_active`, excluded from Degraded, context in episodes; speedtest-coincident timeouts must not inflate unprovoked idle line-outage counts | tested (`is_load_provoked`, `load_incidents`, `support_report`) |
| B9 | Wi-Fi scan by the observer pauses traffic (off-channel) | dedicated `wifi_scan` thread, `scan_active` flag, excluded from Degraded & attributed to observer. A scan by another program (H6, task 0220): the nl80211 `scan` group parser and state (a start within 2 s of our trigger is ours; a lost end clears after 15 s) feed the tick: `scan_active` for each scan, `scan_external` for a scan by another program. The incident text says "own scan" for both (task 0600) | tested (analyze, scan_listen, tick) |
| B10 | Observer moved or cable unplugged by someone | `link_change`; wired no-link time reported separately; Wi-Fi disassociation is outage | tested (analyze) |
| B11 | Both interfaces in one subnet: ARP flux mixes paths | sysctl set by package; `check` verifies; gateway MAC cross-iface check | tested (`check`, `run`, security) |
| B12 | Observer clock not synced / steps | clock sync source (`timesyncd`/`chrony`/`ntpd`) in meta + `host` + `compare` warnings. A `clock_jump` within 5 s of an outage explains at most 5 s of it | tested (compare, analyze) |
| B13 | A person turns Wi-Fi off or selects another network during a run | host, no network incident. Today: `wifi_problem`, `network` (H25; control: H26) | partial (event recorded, no rule reads who ended the connection) |
| B14 | A dock resets the Wi-Fi and the cable adapter together | host. Today: `router_problem`, `host_and_network` (H27; control: H28) | partial (each reset alone is attributed) |
| B15 | The clock steps at the end of a real outage or inside it | network, one outage with its true length. Today a short outage is hidden, or its length is wrong (H31, H32) | partial (`clock_jump` recorded) |

## C. Measurement artefacts (false positives / false negatives)

| ID | Scenario | Expected behaviour | Status |
|---|---|---|---|
| C1 | One internet target down (e.g. a public DNS anycast node) | internet down only if all targets fail | tested |
| C2 | ICMP to the router deprioritised under load | not an outage when internet answers | tested |
| C3 | Late replies after timeout | counted as loss, never matched to the next probe | tested (icmp) |
| C4 | Probe interval longer than a drop (light profile) | report states time resolution per session (`tick_s` from meta) | tested (analyze) |
| C5 | Many probes per second disturb a weak link | probe rate per profile; bytes counted in rx/tx deltas | tested (run, tick) |
| C6 | ISP first hop changes (re-routing) | rediscovery, note event | tested (run) |
| C7 | DNS cached by a local stub resolver | query servers directly, not 127.0.0.53 | tested (`resolvers`) |
| C8 | Speed test server slow or down | fallback URL, error recorded, not an outage | tested (speed) |

## D. Storage and data

| ID | Scenario | Expected behaviour | Status |
|---|---|---|---|
| D1 | Crash in the middle of a line | torn tail truncated on open, seq continues | tested |
| D2 | Crash during gzip of an old day | duplicate files resolved on open; reader skips duplicate seqs | tested |
| D3 | Disk nearly full | events only; then stop writing; event on mode change | tested (store) |
| D4 | Queue full (writer slow) | producers never block; drops counted and reported | tested |
| D5 | Second instance on the same data dir | lock refuses with a clear error | tested |
| D6 | SD card wear (Raspberry Pi) | batched writes, fsync interval | partial (no write-volume estimate in docs) |
| D7 | Day boundary, clock goes backwards; a clock step forward (more than one day) or back, then a return (task 0497) | no backwards rotation. A day file more than one day ahead of a record is a step: the writer closes it plain, writes one note and goes on in today's file; the next open compresses a future day file and does not continue it. A day file that a step left plain is compressed after the clock has stood one hour (`STEP_SETTLE`) on a day more than one day from it, or at the next open. A step of exactly one day looks like midnight: the file of that day is compressed and the rest of the day goes to the next day's file (accepted, no line lost). A return during a step or during the gzip of a day loses no line, and seq has no gap | tested |
| D8 | Schema change in a later version | `v` field; reader keeps old versions readable | partial (only v1 exists) |

## E. Process and operations

| ID | Scenario | Expected behaviour | Status |
|---|---|---|---|
| E1 | Panic in a task | supervisor restarts the task after a bounded, doubling backoff (1 s, 2 s, ... 60 s), `task_restart` event | tested (run: restart events; first gap at least 0.9 s, second gap at least 1.9 s and not shorter than the first; lower bounds only) |
| E2 | Tick loop hangs | watchdog not fed → systemd restarts | tested (run) |
| E3 | Web port in use | monitor continues without UI | tested (wire) |
| E4 | Bad config | refuse to start with the exact field | tested |
| E5 | Upgrade of the package during a session | same session continues after restart; a stored config may miss only a key of the explicit list (`MAY_BE_ABSENT`, today `targets.ipv6`, absent equals `auto`); any other missing, unknown or changed measurement key opens a new session | tested (run: a changed speed setting; an old meta.json without `targets.ipv6`; a changed target opens a new session. unit: `ipv6 = off` with an old meta.json, a missing key not in the list, an unknown key, a changed value each open a new session) |
| E6 | Interface renamed / USB adapter re-plugged | link reads `present=false`, recovers by name | tested (run) |

## F. Web UI and security

| ID | Scenario | Expected behaviour | Status |
|---|---|---|---|
| F1 | UI reachable by everyone on the LAN | read-only; local-only default (127.0.0.1), optional `web.token`, Host check & CSP | tested (web) |
| F2 | Hostile SSID text (`<script>` etc.) | rendered as text only (`textContent`, never `innerHTML`) | tested (web) |
| F3 | Path traversal via session id | ids validated against `[A-Za-z0-9_.-]` and existing `meta.json` | tested (web) |
| F4 | Many SSE clients / slow clients | bounded (16 streams, then 503); a slow client skips records (`event: lagged`), the others keep their feed | tested (web) |
| F5 | SSE live stream disconnects or stalls | Header connection dot switches to reconnecting; the page connects again after 1, 2, 4 … s (at most 30 s, back to 1 s after an open feed); stale-data badge after 60 s without fresh data | tested (web UI) |
| F6 | Report / minutes (history) / compare API fails (500 / 401 / 429) | Inline error with a retry button, never stuck on loading; a 401 opens the sign-in page (task 0440). The test covers the report and the minutes; the compare panel uses the same error row | tested (web UI) |
| F7 | Narrow phone screen (390 px) & live EN ↔ UK language switching | Views render again in place in the new language; the chosen session, the event filter and open sections stay. Zero horizontal overflow at 390 px needs a browser: checked by hand, not by the test | tested (web UI, language switch) |

## How to test what is not tested yet

1. **Network faults without touching the real network:** network namespaces with veth pairs and
   `tc netem` (loss, delay, link down), a dnsmasq-like DHCP responder, and a fake "router" namespace.
   Ubuntu restricts unprivileged user namespaces by default, so this harness runs with sudo or in a
   VM/container in CI.
2. **Observer faults:** `kill -9`, `kill -STOP` (hang → watchdog), memory limit, a slow disk
   (`dm-delay` or a FUSE throttle), clock steps with `faketime`-style injection in unit tests
   (the store already accepts an injected clock).
3. **Long run:** a 72-hour soak on the lab box with the detailed profile, checking memory, file
   sizes, and that the report agrees with the router's own log.
4. **Fuzzing:** netlink TLV parser, HTTP response parser, DNS reply parser, JSONL reader.
