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
| A3 | Router reboots | both paths LinkDown/NoIp/LanDown, DHCP renew, `router_problem`; recovery recorded. This needs a router answer (or a link) in the same run of the monitor, see A19 | tested (`analyze`) |
| A4 | DOCSIS line loss (T3/T4 timeouts, resync) | both paths fail beyond router, `line_problem` (`upstream_problem` when the ISP hop never answers); router log matched (±120 s) | tested (cause, log match) |
| A5 | ISP core/internet beyond first hop down | `internet_problem` | tested (verdict) |
| A6 | DNS only broken | `dns` verdict after 2 failed queries **in a row** (overall or for one server class; public servers never count). A partial failure: A28. A failure on one path only: A27 | tested (DNS memory, verdict) |
| A7 | Router ignores or rate-limits ICMP | path counts as up when TCP/internet answer. Only this part is right today: when the internet fails too, the layer can be wrong (A20, A21) | tested (path up) |
| A8 | Evening congestion (high RTT, low speed, no loss) | Degraded state only when the median RTT of the window is above 50 ms (router) or 150 ms (internet); hourly profile; evening RTT finding; evening speed finding (cable only) | tested (degraded, evening speed, evening RTT) |
| A9 | Bufferbloat: latency rises only under load | RTT during speed test recorded, excluded from Degraded, reported; saturation by one host can induce RTT spikes/stalls on sibling observers and load-coincident micro-drops on the testing host, so episodes during `speedtest_active` must be distinguished from unprovoked idle line outages | tested (`is_load_provoked`, `load_incidents`, `support_report`) |
| A10 | Client roams to an extender/booster with the same SSID | `roam` event at once from nl80211 `CMD_ROAM` or `CMD_CONNECT` to another AP (the station poll is the fallback, one event per roam; a poll event carries its window from the last poll, and the analysis matches the window; a connect without the AP address, as in a Wi-Fi 7 MLO connect, leaves it to the poll), context on episodes, roam count finding | tested (wifi, analyze) |
| A11 | Router changes channel (auto channel, DFS radar on 5 GHz) | `channel_change` event (nl80211 multicast at once, polling as the fallback; one event per change; the new AP's channel after a roam is no channel change); only a change with an exact time is AP-side evidence; a change that only the poll saw gives the `channel_switch` hint line, not AP evidence | tested (wifi, analyze) |
| A12 | Co-channel interference from neighbours | scan shows same-channel networks; busy %; Wi-Fi retry rate delta | tested (retry rate in analyze) |
| A13 | AP deauthenticates the client (reason code) | `wifi_disconnect` event with reason and initiator (`by_ap`) | tested (parser + analyze) |
| A14 | DHCP lease change / IP change mid-run | `link_change` event, probes follow new address | tested (`tick`) |
| A15 | Gateway MAC changes (router swap, ARP spoofing) | `security` event (`gateway_mac_change`) | tested (security) |
| A16 | The default gateway or the DHCP server of this host changes (second DHCP server, rogue gateway) | `security` event (`rogue_gateway`), headline `dhcp_server_changed` for the DHCP server | tested (security) |
| A17 | 2.4 GHz vs 5 GHz behave differently | per-band statistics in `analyze`; multi-adapter context; `compare` | tested (analyze, compare) |
| A18 | Problem only in some rooms | `compare` with network fingerprint matching & ±tol time alignment | tested (compare) |

### A, negative scenarios (audit 2026-12-23)

A negative scenario is a fault that is easy to misread, or a healthy network that looks faulty. **WRONG**
= the program gives the plausible wrong answer today. "Trial" = a throwaway test (classifier, analyzer
and headline on synthetic samples, 2026-12-23) showed it; no test in the repository keeps it. "Code" =
read in the code only.

| ID | Scenario | Expected behaviour | Status |
|---|---|---|---|
| A19 | The router hangs and the links stay up (a switch, or its radio still works). The monitor starts, or starts again, in this outage. Two paths | Seen: no router answer in this run. Right: "the router or something behind it; the router did not answer". Wrong: "All paths reached the router but failed beyond it", `high` | partial (WRONG, trial: `upstream_problem`, also after a restart inside a `router_problem`) |
| A20 | A router that never answers ping hangs, the links stay up. Two paths | Seen: router, ISP hop and internet silent. Right: router or line, not separated. Wrong: the line of the provider | partial (WRONG, trial: "All paths reached the router but failed at the ISP hop", `high`; M17 adds a limit line and changes no verdict) |
| A21 | A router answers ping at first, then drops or limits it (update, load). Later the line fails | Seen: no router answer before and in the outage. Right: router or line, not separated. Wrong: the router | partial (WRONG, trial, two paths: `router_problem`, `high`; one answer in the run is enough for `lan_down`. One path: `single_path`, correct) |
| A22 | Cable only: the router loses power, or the cable or port flaps | Seen: no carrier, so "not measured". Right: name the time without link in the first sentence. Wrong: "clean" | partial (WRONG, trial: half of the session without link gives "Monitoring a single path cleanly", 100 %; only the coverage line shows it. `little_measured` starts below 5 % measured time) |
| A23 | Cable only: carrier, but no address (DHCP fails) | Seen: `no_ip`, for a cable "not measured". Right: no address, look at DHCP. Wrong: "clean" | partial (WRONG, trial: as A22. No address in the whole session: `nothing_measured`, correct) |
| A24 | The cable or port flaps beside a good Wi-Fi | Seen: short times without carrier, `link_change` events. Right: check the cable. Wrong: all healthy | partial (WRONG, trial: 60 flaps of 5 s give "All monitored paths are healthy with no drops recorded") |
| A25 | The ISP hop answers at first, then drops ping. Later the fault is farther away | Seen: the hop silent also in good ticks. Right: beyond the router, line or internet not separated. Wrong: the access line | partial (WRONG, trial: `line_problem`, `high` with two paths, `low` with one; the silence in good ticks is not read) |
| A26 | Wi-Fi gets no internet, but the router answers over Wi-Fi (guest network, filter, address conflict). The cable is good | Seen: router answers in each bad tick. Right: the radio carried the answers; look at the router rules for Wi-Fi. Wrong: the wireless hop | partial (WRONG, trial: `wifi_problem`, "issue is on the wireless hop") |
| A27 | DNS fails on one path only (its own server), the other path is good | Right: DNS of this path. Wrong: the wireless hop or the cable | partial (WRONG, trial with queries without a class: `wifi_problem`, "issue is on the wireless hop") |
| A28 | Partial DNS failure: each second query is lost | Seen: failed queries, never two in a row. Right: name the share of lost queries. Wrong: all healthy | partial (WRONG, trial: "All monitored paths are healthy with no drops recorded") |
| A29 | Captive portal or unpaid bill: the network answers for the internet hosts | Seen: a TCP connect or a refusal counts as an answer. Right: "a sign-in page can be in the way". Wrong: healthy when the portal accepts TCP; the provider when it drops all | partial (code: `internet_answered`, `probe/tcp.rs`; only a speed test sees the page, C8. Detection was dropped, task 0231) |
| A30 | A network with IPv6 only, no IPv4 address; it works | Seen: `no_ip`. Right: "no IPv4; IPv6 is not judged". Wrong: a long outage | partial (WRONG, trial, Wi-Fi only: up 0 % of the time, one outage as long as the session. Cable only: `nothing_measured`) |
| A31 | Only IPv6 fails, IPv4 is good | Seen: `state6` and the IPv6 probes, no reader. Right: name the IPv6 fault. Wrong: healthy | partial (code: known limit in LIMITS.md) |
| A32 | Double NAT: the second (outer) router at home fails, the first one answers | Seen: the first hop outside the home silent. Right: outside the first router; the second router is not excluded. Wrong: the line of the provider | partial (code: a private hop less than 1 ms behind the gateway is skipped, so the hop of the provider is probed and its silence is `line_problem`; a slower box, for example over a Wi-Fi bridge, is taken as the ISP hop) |
| A33 | Two causes at one time: a router outage inside a longer Wi-Fi outage | Right: two faults, or the shorter one named too. Wrong: only Wi-Fi | partial (code: the other path must cover a share of the episode, or the cause stays `wifi_problem`; its own episode is still listed. Fault lab M1–M6) |
| A34 | Maintenance of the provider each night at the same hour | Right: the hour, and on how many nights. Wrong: a timer on this computer, or one bad night shown as a pattern | partial (code: `pt_hour` needs 4 outages, 40 % in one hour, and counts no days: task 0637) |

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
| C1 | One internet target down (e.g. a public DNS anycast node) | internet down only if all targets fail. One target that stays dead makes the path `degraded` all the time, see C9 | tested (no outage) |
| C2 | ICMP to the router deprioritised under load | not an outage when internet answers | tested |
| C3 | Late replies after timeout | counted as loss, never matched to the next probe | tested (icmp) |
| C4 | Probe interval longer than a drop (light profile) | report states time resolution per session (`tick_s` from meta) | tested (analyze) |
| C5 | Many probes per second disturb a weak link | probe rate per profile; bytes counted in rx/tx deltas | tested (run, tick) |
| C6 | ISP first hop changes (re-routing) | rediscovery, note event | tested (run) |
| C7 | DNS cached by a local stub resolver | query servers directly, not 127.0.0.53 | tested (`resolvers`) |
| C8 | Speed test server slow or down | fallback URL, error recorded, not an outage | tested (speed) |
| C9 | One of three internet targets stays dead for days, the line is good | Seen: one lost answer in each tick. Right: name the target, no quality problem. Wrong: loss on the line | partial (WRONG, trial: "No outages, but … had loss or delay for 100% of the time") |
| C10 | A healthy line with a long delay (satellite, far provider) | Right: the usual delay of this line. Wrong: a quality problem | partial (code: a median internet RTT above 150 ms is `degraded` in each tick; there is no usual level for each line) |
| C11 | Short flaps: 1 s lost every few seconds | Seen: bad ticks closer than the merge gap. Right: many short losses, with the good time between them. Wrong: one long full outage | partial (code: one episode; its duration has the good seconds too, the availability has not) |
| C12 | An outage is open when the session starts or ends | Right: its real length is not known. Wrong: the measured length as a fact, or a layer without earlier answers (A19) | partial (code: after a named monitor gap the start is marked (M9a); the first tick of a session and the end have no mark in the report) |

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

1. **Rules (no network):** give synthetic samples to `PathClassifier`, then to `Analyzer`, then to
   `verdict::headline`, and compare the exact sentence. A19 to A28, A30 and C9 fail this way today; the
   helper `run_full` in `analyze/tests/one_path_evidence.rs` is the pattern. Whole sessions with the
   exact sentences: task 0657; the generated `testdata/golden/synthetic-*` are the first ones.
   A state that is set by hand (as in `samp`) skips the classifier and hides these defects.
   **Network faults without touching the real network:** the fault lab
   ([design](design/fault-lab.md), tasks 0740 to 0748, not built): network namespaces with veth pairs
   and `tc netem`, a witness that proves that the fault occurred, and a scorer. It runs as a manual job
   on a disposable machine. Its list does not have A19, A21, A22, A24 to A28 and A30 yet.
2. **Observer faults:** `kill -9`, `kill -STOP` (hang → watchdog), memory limit, a slow disk
   (`dm-delay` or a FUSE throttle), clock steps with `faketime`-style injection in unit tests
   (the store already accepts an injected clock).
3. **Long run:** a 72-hour soak on the lab box with the detailed profile, checking memory, file
   sizes, and that the report agrees with the router's own log.
4. **Fuzzing:** netlink TLV parser, HTTP response parser, DNS reply parser, JSONL reader.
