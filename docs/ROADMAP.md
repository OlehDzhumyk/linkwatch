# linkwatch Roadmap & Planned Features

Design specifications for upcoming capabilities and how each should work safely within `linkwatch`'s architecture (pure Rust, `#![forbid(unsafe_code)]`, strict offline CSP, RAM-only secrets).

> **Shipped in `v0.4.0`:** MikroTik RouterOS REST adapter, SNMP `IF-MIB` interface error/discard counters, CVE query normalization + firmware comparison + offline `cve-bundle.json[.gz]` support, RF wall/floor obstacle loss calculation (`RfPathEstimate`), Web UI Markdown/JSON export (`/api/report/export` & `/api/compare`), `[alerts]` webhook/`ntfy` notifications, gateway port & UPnP checks in `linkwatch check`, extensible UI `i18n` (`EN`/`UA`), and multi-arch CI/CD releases.

---

## Before 1.0

Target structure and refactor order: [ARCHITECTURE.md](ARCHITECTURE.md).
Evidence collection and the canary journey (design 0417, owner answers 2026-12-08): [design/EVIDENCE-AND-CANARY.md](design/EVIDENCE-AND-CANARY.md).

State at 1.0.0-rc.1 (2026-12-11); 1.1.1 is the last release (2026-12-20):

- IPv6 probing: done (task 0462, ADR 0012). Each tick probes IPv6 per path beside IPv4 and stores it. No verdict reads IPv6 yet.
- Published release binaries: done. GitHub Releases have `.deb` and `.tar.gz` files for amd64 and arm64.
- Memory: done. The live report is incremental (R9, section 9). With retention on (the package config sets it), the live analysis reads only the last 7 days, 3 on a host with little RAM (ADR 0013). A 60-day session stays under the 96 MB bound of its test, and the real 5-day session stays near 54 MB after 24 support packs (section 9).
- Peripheral features (RF wall model, CVE/KEV, SNMP/MikroTik adapters, rogue DHCP.) were frozen; the owner allowed them on 2026-12-21.

## After 1.0

The full list is in [tasks/](../tasks/README.md) (`ak tasks list`). Order (owner 2026-12-22): first collect all possible data on
each platform ([design/collection-inventory.md](design/collection-inventory.md)), then the analysis, the web UI last. The main items:

- **The map of all planned features, their conflicts and one order of work (draft): [design/feature-map.md](design/feature-map.md).**
- The remaining collectors for Linux (tasks 0667 to 0688), then an observer for macOS (0756, 0757, 0678, 0679). Windows: maybe later.
- A history of the devices in the home network ([design/home-devices.md](design/home-devices.md), tasks 0691 to 0697).
- A load test between two of the owner's devices, started by a person ([design/load-and-pair-tests.md](design/load-and-pair-tests.md), tasks 0708 to 0716). Accepted 2026-12-22, not started. Refused ideas for later: section 15 there.
- Several devices with linkwatch in one home: one is the console, each is a meter ([design/console-and-meters.md](design/console-and-meters.md), tasks 0717 to 0727). Draft for the owner. Tasks 0717 to 0720 come before the first load test.
- Validate verdicts on real recorded nights. The real fixtures are local only (`testdata/golden/local-*`) and have no labels of the true cause; the committed fixtures are synthetic. Label the nights, publish redacted real fixtures, and build the fault lab (next line).
- Fault lab: a score of the verdicts against known faults ([design/fault-lab.md](design/fault-lab.md), tasks 0740 to 0748). Draft for the owner, 2026-12-23, not started.
- Check the numbers of linkwatch against trusted programs, `tcpdump`, `irtt`, `iperf3` and `tc netem` ([design/reference-tools.md](design/reference-tools.md)). Draft for the owner, 2026-12-23, not started, no task yet.
- Measure memory and time on a Raspberry Pi (the numbers in section 9 are from amd64 and from a Docker VM on a Mac).
- Verdicts that read the IPv6 probes.
- A ready Raspberry Pi image for the technical home user (task 0430).

---

## 1. Visual Site Layout Editor (Web UI)

**Goal:** Create and edit building/unit floor plans directly in the browser without hand-writing TOML coordinates, while keeping `site.toml` as the single clean source of truth.

### Intended Workflow
1. Add an optional **Edit layout** mode behind `[web] token` authentication on the **Map** tab.
2. Provide interactive grid snapping (0.25 m / 0.5 m step) to:
   - Draw or resize rectangular/polygonal rooms with `id` and `name`.
   - Mark `fixed` non-testable blocks (bathrooms, lift shafts, stairwells).
   - Draw `walls` along grid edges or point-to-point with selectable material (`drywall`, `glass`, `wood`, `brick`, `concrete`) and optional `thickness_cm`.
   - Snap `doors` (`interior`, `exit`, `fire`, `balcony`) onto walls with hinge swing (`left`, `right`, `double`, `sliding`).
   - Place `router`, `ap`, `booster`, and `probe` markers on the floor plan.
3. **Export / Apply:**
   - Generate valid deterministic TOML preview (`Export site.toml`) usable with zero server disk writes.
   - Optionally persist via a token-guarded `POST /api/site` endpoint (validating the full schema through `Site::parse()` and performing atomic write + live reload).

---

## 2. Interactive SVG RF Ray Overlay (done)

The **Map** tab draws the dashed ray from the nearest `router`/`ap` marker to the centre of the selected room, marks each wall that the ray crosses and shows the estimated loss in dB (`appendRfRay` in `src/web/ui/src/site.ts`, numbers from `Site::estimate_rf()`).

---

## 3. Additional Router Diagnostics Adapters

**Goal:** Expand `crates/lw-router/src/audit.rs` cleanly behind the existing `RouterAdapterKind` dispatch while staying read-only and credential-safe.

| Planned Adapter | Transport & Auth | Data Collected |
|---|---|---|
| **`ssh_readonly`** | Pure-Rust SSH (`russh` when vetted with zero C deps) running allowlisted read-only info commands | `uname`, wireless config summary (`uci show wireless` on OpenWrt, read-only system info) |
| **`router_log_pull`** | Adapter-specific log endpoint (where supported without screen-scraping arbitrary HTML) | Auto-correlate router/modem disconnects inside `/api/report` without manual copy-paste |

All new adapters must enforce `validate_local_host()` (private/loopback IPv4 only), strict timeouts (`<= 3 s`), bounded response sizes, and RAM-only credentials.

---

## 4. End-of-Life Tracking & UI Session Compare

- **Router EOL Warnings:** Flag hardware/firmware families in `crates/lw-router/src/advice.rs` when vendor security support is older than a configurable threshold (e.g. 3 years).
- ~~**Web UI Multi-Session Compare View**~~ — done in 0.5.0 (Sessions view).
- **Additional UI Languages:** Community locale files following [docs/I18N.md](I18N.md) (Spanish, Polish, German, French, etc.).

---

## 5. Dependency hygiene

- **Replace `chrono`** (RUSTSEC-2026-0543, unmaintained) with `jiff`; until then the advisory is
  ignored in `deny.toml`.
- **Major updates proposed by Dependabot** need code changes; they are done as separate pull
  requests, never merged blind. Done: axum 0.8, md-5 0.11. Open: netlink-sys 0.9.

---

## 6. Support & Escalation Report Pack (done)

Built in `crates/lw-support-report/src/`, CLI `support-report`, `GET /api/support-report` and the **Sessions** tab. The text below is the design it was built from.

> **Full design & 12 branching scenarios (load on demand when implementing):** [docs/SUPPORT-REPORT-DESIGN.md](SUPPORT-REPORT-DESIGN.md).

**Goal & Module Boundary:** Turn raw diagnostics into an actionable, redacted, audience-specific escalation package without duplicating any detection logic.
- Implement a dedicated pure-Rust synthesis and redaction module `crates/lw-support-report/src/` (`#![forbid(unsafe_code)]`, offline-first, CSP-safe).
- Keep `analyze` and `compare` (`crates/lw-core`) strictly as forensic detection engines, and `crates/lw-router/src/advice.rs`, `crates/lw-router/src/audit.rs`, and `crates/lw-router/src/cve.rs` strictly as diagnostic producers. `support_report` consumes their typed outputs (`Report`, `CompareReport`, `AdviceResponse`, `RouterAudit`, `CveLookupResponse`, `RfPathEstimate`) and formats them for external recipients.

### Audience Profiles (`SupportAudience`)
1. **`isp` — ISP Support Ticket** (built to skip tier-1 reboot scripts):
   - Wired-vs-Wi-Fi isolation proof (Ethernet baseline vs wireless hop over overlapping windows).
   - Exact outage/micro-drop timestamps in both **UTC and local time**, duration, and path state.
   - Router telemetry proof (`uptime_s`, `0` reboots vs WAN resets, `wan_status`, `isp_hop` reachability).
   - Throughput & latency-under-load (bufferbloat) summary distinguishing idle drops from load saturation.
   - **"Already ruled out"** checklist: Ethernet cable tested, NTP clock synced, Wi-Fi power-save disabled, local observer faults excluded.
   - Concrete tier-2 asks (e.g., check CMTS/ONT/line logs at exact timestamps).
2. **`landlord` — Property Owner / Manager Brief:**
   - Plain-language verdict separating ISP line reliability from building/unit Wi-Fi coverage.
   - Room-by-room availability, signal, retry rate, and `RfPathEstimate` wall/material obstacle summary table.
   - Practical fix comparison backed by data (e.g. why adding a wired hallway AP resolves multi-wall attenuation, whereas cheap wireless repeaters increase co-channel contention).
3. **`admin` — Local Admin / Hardware Vendor Escalation:**
   - Router hardware/firmware inventory, open LAN management ports (`Telnet`/`HTTP`/`HTTPS`/DNS), and CVE + CISA KEV summary.
   - Radio and security configuration findings (2.4 GHz channel overlap/40 MHz, 5 GHz co-channel sharing, `WPA2-TKIP`/WEP/WPS/PMF flags, bufferbloat under load).
   - Step-by-step hardening checklist and firmware upgrade or EOL hardware replacement asks.

### Evidence-Gated "Requests to Support" (`SupportAsk`)
Deterministic rules emit support requests **only** when backed by measured evidence and cite exact timestamps/metrics. Include **negative gating** to prevent misdirected tickets:
- `WifiProblem` / `LocalOnly` while Ethernet stays ~100% online → explicitly instructs **not** to file an ISP line fault ticket and routes asks to `landlord` / `admin`.
- `LineProblem` / `SharedOutage` (cable failed while gateway answered) → requests upstream CMTS/ONT/access-line log check at the exact UTC + local timestamps.
- `RouterProblem` or `uptime_resets > 0` → requests router hardware/power/firmware check or unit replacement.
- Speedtest/load-provoked timeouts & elevated loaded RTT (`loaded_net_rtt_med`) → separates saturation bufferbloat from unprovoked line outages; recommends router SQM/AQM or bridge mode + dedicated router.
- `Dns` failures while IP probes succeed → requests ISP resolver check or alternate DNS configuration.
- Matched CVEs / EOL firmware / insecure open ports or legacy Wi-Fi ciphers → emits firmware upgrade, port lockdown, or cipher migration asks.

### Privacy & Redaction (`RedactionLevel`)
- **`none`:** Internal operator view; preserves full IDs, local IPs, BSSIDs, and hostnames.
- **`standard` (default for `isp` / `landlord`):** Masks the device half (the last 3 octets) of BSSID/MAC addresses and keeps the vendor half, omits LAN client scan details, and strips `[web] token` values and local filesystem paths.
- **`strict` (for public forums / bug reports):** Applies `standard` redaction plus replaces private LAN and ISP hop IPs with RFC 5737 documentation placeholders and generalizes point/unit identifiers.

### Output Formats & Independent Export Language
- **Ticket Text (`.txt`, `<= 2000` chars):** Concise copy-paste summary sized for live chat and ISP web ticket forms.
- **Full Markdown (`.md`):** Structured report with evidence tables, timeline highlights, and asks.
- **Printable HTML (`.html`):** Self-contained offline document with `@media print` styling so browsers can Save-as-PDF without adding external PDF crates.
- **JSON (`SupportPack`):** Typed output using translatable `Msg` codes + args, exported for TS bindings.
- **Independent language choice:** `--lang en|uk` (Rust texts of `crates/lw-support-report`; no Russian) works independently of the Web UI language, allowing diagnostics in one language and ticket export in another.

### Prerequisites & Interfaces
1. **Report model additions:** Expose `loaded_gw_rtt_med` / `loaded_net_rtt_med` in `/api/report` (`ReportIface`), distinguish load/speedtest-provoked episodes from unprovoked idle outages in `ReportResponse`, and attach per-point `RfPathEstimate` data into multi-session summaries.
2. **CLI:** `linkwatch support-report --audience isp|landlord|admin --lang en|uk --redact standard|strict|none --format text|md|html|json [sessions...]`
3. **Web API & UI:** `GET /api/support-report` plus a **Support report** trigger on the **Sessions** tab opening a CSP-safe `<dialog>` with audience/language/redaction toggles, live preview, copy-to-clipboard button, and `<a download>` links for `.md` and printable `.html`.

---

## 7. Deployment, Discovery & Onboarding

Current pain points (`:8080` collisions, DHCP IP drift, mobile token entry friction, firewall/AP-isolation blindness, Docker `bridge` pitfalls, and manual `scp` between probes) plus ten branching deployment scenarios (`D1`–`D10`) and a prioritized P0–P3 implementation backlog are documented in [DEPLOYMENT-SCENARIOS.md](DEPLOYMENT-SCENARIOS.md).

---

## 8. Host Isolation, Calibration & Self-Check

Twelve branching host/observer artefact scenarios (`H1`–`H12`), active deep preflight verification (`check --deep`), co-located two-probe hardware calibration (`calibrate`), continuous zero-overhead sentinels, and a structured **Observer Trust Score** (`Clean | Caution | Polluted`) are scoped in [HOST-ISOLATION-SCENARIOS.md](HOST-ISOLATION-SCENARIOS.md).


---

## 9. Live report cost

Measured with `cargo test --release perf_tests -- --ignored --nocapture --test-threads=1` (`crates/lw-session/src/analysis_tests/perf_tests.rs`). Input: 7 days, 2 interfaces, 1 s ticks (1.21 M samples, 1.39 M lines in all with Wi-Fi, channel and host records, 1156 events, 250 episodes), written to disk by the real store writer (`store::synth`: day files, rotation, gzip of closed days; 35 MB on disk). A Raspberry Pi is slower than the machines below, roughly 3 to 6 times for one core. No Pi number exists yet.

| Step | Before R9 (c95cdfe) | After R9 |
|---|---|---|
| Parse all lines only (`store::read::iter`) | 5.0 s | 5.5 to 6.2 s (same code; noise) |
| `session::load`, 7 days | 5.6 to 6.5 s, VmHWM 73 to 76 MB (+57 MB) | 5.8 to 6.7 s, VmHWM 63 to 65 MB (+46 MB) |
| Live report: first `refresh` + `report` | (= `session::load`) | 5.3 to 5.5 s + 0.27 s, VmHWM 64 to 66 MB |
| Live report: 5 min of new data (690 lines) | 5.6 to 6.5 s (full reload) | 0.003 s read + 0.26 to 0.29 s report, VmHWM 64 to 66 MB (+4 MB over the steady 60 to 62 MB) |

These are from a Linux Docker VM on a Mac (aarch64, 10 vCPU, 8 GB, other containers running), release build without LTO (`CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16`; the thin-LTO build was killed for lack of memory in that VM). Timings vary by about 15 % between runs. One earlier baseline on an amd64 Linux host (4 cores, thin LTO, a real monitor running next to it): parse 7.1 s, `session::load` 8.35 s, VmHWM 68 MB (+58 MB).

Check before 1.0 (task 0241, 2026-12-06): an A/B of the same test, 6 rounds, alternating, on the same Docker VM at the same time (the VM was busier than above, so compare the two columns, not the table). Before the crate split (`21980bb`) against master (`cdb18d1`), medians: `session::load` 7.71 s against 8.49 s (+10 %, slower in 5 of 6 rounds); parse only 6.69 s against 7.17 s (+7 %); VmHWM of the load 41 to 46 MB against 31 to 34 MB (-23 %); live refresh of 5 min 0.30 s against 0.30 s. Inside the 20 % limit of RELEASE-1.0 A11. The line reader did not change in that range; the likely cause is the crate split (S1) in a build without LTO, not verified. `many_events_many_episodes` changed its input in `ab71f05`, so its 0.07 s below is not comparable: the same A/B gave finish 5.66 to 5.69 s against 5.53 to 5.71 s (no change).

What the numbers say: a rebuild of the whole session costs about 6 s here and is bound by reading and parsing JSON, not by the analyzer (the analyzer alone, fed from memory, takes 0.5 to 0.8 s and +52 MB). The live report now reads only the new lines, so its cost is the finishing stages. Old measurement, before task 0238: 0.27 s here (it sorted the RTT lists for the percentiles), and 60 to 62 MB for the analyzer state of 7 days, plus 4 MB while a report is built. Since task 0238 the RTTs are counts per value in sorted order, so a report sorts no list with all RTTs; these two numbers were not measured again. The finishing stages still grow with the lists that have one value per minute or per poll (below). The web reuses a report for 1 min (`REPORT_FRESH`, was 5 min).

How it works (`crates/lw-session/src/live.rs`): `LiveSession` keeps the `Analyzer` and the loader's accumulators, plus one read position per stream (day, bytes of the `.gz` part and of the `.jsonl` part, highest `seq`). `refresh()` takes only complete new lines. Positions count uncompressed bytes, so a day file that the writer gzips between two refreshes is read on from the same place. `report()` is `session::load` for the lines read so far (tests: every golden fixture, a 2.5-day session written by the store writer in chunks, a rotation between refreshes). `Analyzer::report(&mut self)` leaves the analyzer usable; it only sorts lists by time and settles the RTT counts in place.

Memory cuts made (no snapshot changed): each probe RTT is counted once in the list of its hour, and the overall, peak and off-peak percentiles read the counts of those hours together (before task 0238 the lists kept each RTT); only the event kinds that a stage reads are kept (state and verdict changes, notes, stops and fingerprints are dropped; they are the most frequent kinds in a long session). The earlier change stays: `finish` sorts events, throttle times, router reboot times and per-interface signal/busy once and finds each window by binary search (`many_events_many_episodes`: 54 000 events, 2000 episodes, 1.79 s before, 0.07 s after).

Not done, because it would change results: dropping the `detail` strings of host alerts and security events (every episode note shows them) and capping events per interface and hour (the notes and facts of an episode read the events around it). The RTT lists have a bound since task 0238 (below). Open: measure on a real Pi.

RTT lists with a bound (task 0238, ADR 0022, 2026-12-22): before, each RTT was kept (4 bytes) per hour of the day and per band, about 2.1 MB per day for two paths at 1 s ticks. Now each list keeps counts per value (`crates/lw-core/src/analyze/rtt_counts.rs`): at most 36 KiB per list, for any session length, so at most 1.7 MB per path for its hours, and 72 KiB more for each band and for the time under load. A 60-day session needs the same as a 7-day one (test `the_rtt_lists_of_sixty_days_are_not_larger_than_those_of_a_week`). Error of a median or a percentile: at most 0.4 % (1/256), and none up to 4096 different values in a list.

What still grows, one value per minute or per poll (calculated from the sizes of the types, not measured; spare room of the lists not included; the usual rates: Wi-Fi 10 s, router 15 s):

| List | Bytes per day |
|---|---|
| Signal, busy, RX busy and frequency of one Wi-Fi path | 0.7 MB |
| Minute medians | 0.16 MB per path |
| LAN samples, power-save and throttle times | below 0.1 MB each |

So a whole session without retention still has no bound: it grows by about 1.4 MB per day (measured, below), from the Wi-Fi readings and the values per minute. No task owns this rest yet. The live analysis with retention reads 7 days only.

Router polls with a bound (task 0615, 2026-12-22): before, each `RouterSample` was kept whole, 2.0 MB per day (calculated). Now `crates/lw-core/src/analyze/router_acc.rs` keeps the three rates that the report shows as counts per value (`rtt_counts.rs`, 108 KiB in all), the uptimes of the last 48 h (24 bytes per poll: 0.28 MB at 15 s, 0.39 MB with the spare room of the list), one entry per reboot and one per span of WAN-down polls. So the polls cost nothing more per day (calculated), and a 60-day session has as many entries as a 7-day one with the same changes (test `the_router_state_of_sixty_days_is_not_larger_than_that_of_a_week`). The 48 h are there because a clock step back can bring a poll with an earlier time. Exception: WAN-down polls more than 60 s apart (a poll interval above 60 s, or failed polls) each make a span of 24 bytes, at most 34 kB per day of WAN down. The next lists of the table are not as simple: the Wi-Fi signal and busy values are read as a median around each episode, so a bound would change what an episode shows.

Times without a measurement with a bound (task 0622, 2026-12-22): `crates/lw-core/src/analyze/unmeasured.rs` keeps for each path when it had no link, no probe result or no sample; `compare` and the support pack need the times. One entry has 24 bytes. The list has at most 4096 entries per path, 96 KiB (calculated), for any session length: one entry in 10 minutes for 30 days. Above it, a quarter of the entries is joined with the next one, the pairs that make the shortest times first. The measured time between two joined entries then counts as not measured. So a path loses proof, and a time without a measurement never counts as up (tests `thirty_days_of_short_outs_keep_the_bound_and_lose_only_proof`, `a_bad_day_does_not_take_the_proof_of_the_good_ones`). Example: a path that loses its link in each minute for 30 days has joined times of up to about 31 minutes in the old part of the session (a simulation of the rule).

Measured (phase C of the 60-day test below, after task 0615): the step from 30 to 60 days costs 42 744 kB, about 1.4 MB per day. The lists that this session fills (one Wi-Fi path, minute medians of two paths) are about 1.0 MB per day in the table; the rest is not explained (spare room of the lists, episodes and events, noise). Before task 0615 the same step cost 65 644 kB, about 2.2 MB per day. So the router records cost about 23 MB in 30 days (0.8 MB per day) by measurement, less than the 2.0 MB per day calculated. The two numbers are from one run each, and opens of equal size differ by up to about 8 MB. The synthetic session has router records every 15 s, but without the text fields for source, model, access type and last error; whole records of a router that reports them cost more. It has no LAN samples, no speed tests, no power-save or throttle events and only one Wi-Fi path, so the numbers do not contain them.

Day size of all streams (task 0326 round 2a, 2026-12-08): one synthetic day of 2 paths at 1 s ticks with every stream at its live rate (samples; heartbeat, host, counters, Wi-Fi and channel load every 10 s; router every 15 s; LAN every 300 s; scan and survey every 20 min; speed hourly; rtnl and DHCP events), the line shapes taken from a recorded session and written as `Envelope` lines, gzip level 6. Plain: 120.6 MB (115.0 MiB): samples 100.0 MB, host 10.1 MB, Wi-Fi 6.1 MB, events 4.3 MB, speed 7 kB. Gzipped: 10.3 MB (9.84 MiB), ratio 11.7 (a recorded 20 min session: 10.8). So the 35 MB of 7 days above is the core streams only; with all streams a gzipped day is about 10 MB. Retention uses these numbers: `GZ_RATIO_EST` = 11 (a plain current day counts at its length / 11 against `max_bytes`), and `RETENTION_MIN_BYTES` = 320 MiB = 2 × (one plain day + 4 gzipped days: yesterday and 3 days of an open incident), rounded up (ADR 0013 D1 rule 3 estimated 192 MiB).

Window of a 60-day session (task 0326 round 2b, review r1 f1, 2026-12-09): `cargo test --release -p lw-session sixty_day -- --ignored --nocapture --test-threads=1` (`sixty_day_continuous_session_window_memory`), local Docker (deskd-dev-check), release build, at commit 9fd937df. A continuous session of 2 paths at 1 s ticks with every stream, the collector streams included; the live analysis opens the 7-day window (`ANALYSIS_WINDOW_DAYS`) only.

| Session length | On disk | Window lines | Episodes | VmHWM (absolute) | Above the base |
|---|---|---|---|---|---|
| 30 days | 90 MB | 1 387 292 | 227 | 30 580 kB | 22 456 kB (base 8 124 kB) |
| 60 days | 156 MB | 1 387 291 | 225 | 33 796 kB | 14 120 kB (base 19 676 kB) |
| 30 days, larger day (82b4769f) | 98 MB | 1 478 492 | 227 | 42 740 kB | 34 616 kB (base 8 124 kB) |
| 60 days, larger day (82b4769f) | 172 MB | 1 478 491 | 225 | 52 520 kB | 26 624 kB (base 25 896 kB) |
| 30 days, phase A (measured on 45851827) | | | | 42 884 kB | 34 832 kB (base 8 052 kB) |
| 60 days, phase A (measured on 45851827) | | | | 54 636 kB | 28 672 kB (base 25 964 kB) |
| 60 days, phase B, analysis alone (measured on 45851827) | | | | 56 684 kB | 2 048 kB (base 54 636 kB) |
| 30 days, phase B, analysis alone (measured on 45851827) | | | | 58 732 kB | 2 048 kB (base 56 684 kB) |
| 60 days again, phase B, analysis alone (measured on 45851827) | | | | 60 780 kB | 2 048 kB (base 58 732 kB) |

The window reads the same lines at both lengths, and the absolute peak grows by 11 % (the test process also holds the writer and the generator of 30 more days). "Above the base" is not a measure of the window: the base grows between the two days. So the test asserts on the absolute VmHWM (at most 96 MB) and on the ratio day 60 / day 30 (at most 1.25). Size of a test day against a recorded day (line counts only): two recorded sessions of 12 and 20 min give about 194 000 and 214 000 lines a day, without the collector streams of tasks 0421 to 0425 (they are older). The test day of 9fd937df had no heartbeat or router lines; after it, the test adds them (heartbeat every 10 s, router every 15 s), about 233 000 lines a day: the recorded day plus the collector streams. Expected effect: about 7 % more window lines and 2 to 3 MB more peak, far below the 96 MB bound. Measured with the larger day at 82b4769f (same command and host, coordinator, 2026-12-09): 6.6 % more window lines, but 12 to 19 MB more peak, not 2 to 3 MB; ratio day 60 / day 30 = 1.23, close to the 1.25 limit. Cause (task 0326 round 2c, 2026-12-09; measured below on 45851827): the numbers above point at the test process (writer, generator), not the analysis: from day 30 to day 60 the base (the RSS before the window opens: the writer, the generator and the memory that they freed but the allocator keeps) grows by 17.8 MB (8 124 to 25 896 kB), while the absolute peak grows by 9.8 MB and the part above the base goes down by 8.0 MB (34 616 to 26 624 kB). The window reads the same lines (1 478 492 and 1 478 491). So the window itself does not grow; the peak at day 60 is higher because it starts from a larger process. "Above the base" alone cannot prove it (the window can reuse memory that the writer freed), so the test now has a phase B: after the 60 days are written, the writer and the generator are dropped, and the windows of day 60, day 30 (a folder with hard links to the first 30 days) and day 60 again open with the analysis alone in the process. The ratio rule (at most 1.25) is checked on phase B, on the memory above the base (the base is the same for the three opens there); phase A (writer in the process) is printed and keeps the 96 MB bound. Measured on 45851827 (coordinator, local Docker, 2026-12-09; the test passes, golden check ok): ratio day 60 / day 30 = 1.274 in phase A (absolute VmHWM, printed only) and 1.000 in phase B (above the base, the asserted rule); on 037690ba it was 1.180 and 1.000. Caveat: VmHWM is a high-water mark, so "above the base" in phase B is small once an earlier open set a higher peak (the day-30 window with 1.63 M lines shows the same 2 048 kB as day 60 with 1.48 M lines); so the B ratio does not prove that the window is flat. Since task 0238 phase B compares how much the resident memory grows with each open, and keeps every open alive, so no open uses the memory of an earlier one. The test also has another RTT in each tick now, and a phase C that opens the whole session of 30 and 60 days. **The table above is old (before task 0238).** Its session had 7 different RTTs, so do not compare it with the next table.

The same test after task 0238 (coordinator, 2026-12-22): local Docker VM on a Mac (aarch64), release build with the settings of the project, a trial merge of the branch with 31460ec1, other jobs on the Mac at the same time. It passed in 1352 s.

| Phase | Session length | Lines | Episodes | Memory |
|---|---|---|---|---|
| A, 7-day window, writer in the process | 30 days | 1 478 492 | | VmHWM 33 384 kB (limit 98 304 kB) |
| A, 7-day window, writer in the process | 60 days | 1 478 491 | | VmHWM 35 328 kB (limit 98 304 kB) |
| B, 7-day window, analysis alone | 30 days | 1 634 123 | 250 | RSS grew by 26 432 kB |
| B, 7-day window, analysis alone | 60 days | 1 478 491 | 225 | RSS grew by 18 984 kB |
| C, whole session, no window | 30 days | 7 159 015 | | RSS grew by 130 980 kB |
| C, whole session, no window | 60 days | 14 006 768 | | RSS grew by 196 624 kB |

Ratio day 60 / day 30: 0.718 in B (limit 1.25), 1.501 in C. The noise between equal opens is large: the three opens before B, on the same data as day 60, grew by 3 892, 27 360 and 24 772 kB (the first one probably used memory that the writer freed). So B shows no growth with the session length, but it cannot show a small one. C has a limit too: the 60-day session may grow by at most 55 000 kB more than the 30-day one (`MAX_GROWTH_30_DAYS_KB`; 96 000 kB before task 0615).

The same test after task 0615 (coordinator, 2026-12-22): local Docker, release build, a trial merge of the first version of the branch. It passed in 1333 s, with the limit of 96 000 kB.

| Phase C, whole session, no window | RSS grew by | Peak above the base |
|---|---|---|
| 30 days | 40 248 kB | 57 956 kB |
| 60 days | 82 992 kB | 106 756 kB |

The growth from 30 to 60 days is 42 744 kB, so the run also passes the new limit of 55 000 kB; the 65 644 kB before task 0615 fail it, and the old RTT lists would add about 60 750 kB (calculated) and fail it too. Ratio day 60 / day 30 in B: 0.969. One list with 4 bytes per tick (about 10 000 kB in 30 days) can stay below the limit; the tests in `lw-core` named above count the entries of the RTT lists and of the router state exactly.

Web builds and malloc arenas (task 0508, 2026-12-11): `cargo test --release -p lw-web build_rss -- --ignored --nocapture --test-threads=1` (`build_rss_after_24_whole_session_builds_stays_under_the_bound`), local Docker (CI image, volume `lw-target-local`), release build. A synthetic 5-day session (the `Gen` shape of `sixty_day`, without the router and rtnl lines); the web report, then 4 rounds of 6 support packs (every audience and language, sent at the same time), while other work holds 8 threads of the blocking pool before each round. VmRSS from `/proc/self/status`; bound `BUILD_RSS_BOUND_KB` = 32 MB.

| Run | After the report | Round 1 (7 builds) | Round 2 | Round 3 | Round 4 (25 builds) |
|---|---|---|---|---|---|
| Base f48847ea (builds on the blocking pool), run 1 | 15 400 kB | 57 936 kB | 56 320 kB | 58 468 kB | 89 208 kB |
| Base, run 2 | 15 044 kB | 31 856 kB | 34 424 kB | 59 292 kB | 47 872 kB |
| Base, run 3 (test at the red commit) | 17 084 kB | 48 220 kB | 66 988 kB | 73 396 kB | 70 700 kB |
| One build thread (ADR 0020), run 1 | 14 668 kB | 18 396 kB | 17 292 kB | 16 224 kB | 17 728 kB |
| One build thread, run 2 | 14 564 kB | 16 108 kB | 17 516 kB | 17 040 kB | 16 844 kB |
| One build thread, run 3 | 14 436 kB | 20 556 kB | 20 912 kB | 21 820 kB | 21 900 kB |

Without other blocking work the pool has one thread, all builds land on it, and the base also stays at 22 MB: the growth follows the number of pool threads that took a build, as task 0508 says. On the base the end value varies (48 to 89 MB) with which threads take the builds; with one build thread it stays within 17 to 22 MB and grows at most 7 % from round 1 to round 4. The real 5-day lab session costs more per build (about 40 MB, task 0244: 235 MB after 24 builds); it was not measured again here.

Real session (task 0508, 2026-12-11): the copied 5-day lab session of task 0244, a release build of master `1a4c80ea` in local Docker (10 vCPU, 4 GB), the service with one web report, then 4 rounds of 6 support packs, 3 runs. VmRSS after 24 packs: 50.3 to 53.6 MB (task 0244 before 0508: 235.5 MB peak; bound 128 MB). From round 3 to round 4 it grows 16 to 28 kB. One build still peaks near 42 MB; the builds no longer add up per thread. One host only; no Pi number.
