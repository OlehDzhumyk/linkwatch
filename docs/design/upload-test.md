# Upload test and the delay under upload (spec for task 0232)

Status: postponed by the owner, 2026-12-23: do not build it. Only step U1 (0635) stays; the owner accepted it with feature-interaction.md D5. Docs only. Base: af2635f4.
Task: [0232](../../tasks/0232-n14-upload-throughput-and-upload-bufferbloat.md).
Facts from the web carry a mark [W1]..[W15]: the list with links is section 9. All were read on 2026-12-22.
"Unknown": no provider page answers the question. "Not checked": nobody looked. "Estimate": not a measurement.

**The main result.** One public service was found whose terms allow such a program: M-Lab [W1]. Its price is
privacy: it publishes the public IP address and the time of each test, and keeps them [W3]. The same protocol
(ndt7) also works with a server that the user runs [W6]. So one client serves both, and the user's own server
can come first. A second result: today's download advice "turn on SQM" does not check if the queue is in the own
Wi-Fi. That error is on master now, and the upload rule must not copy it (section 5.4).

## 1. What a user gets

| Case | The sentence on the page |
|---|---|
| Speed | "Upload: 18 Mbit/s (3 tests)." |
| Queue behind the router | "During an upload, the delay to the internet rises from 15 to 600 ms. Video calls can freeze. The queue is in the router or the modem. Turn on smart queue management (SQM) in the router." |
| Queue in the own Wi-Fi | "During an upload, the delay to the router itself rises. The narrow part is the Wi-Fi, not the internet line. Move closer or use a cable. SQM for the internet line does not help here." |
| No problem | "The delay did not rise during uploads." |
| Not measured | "Upload was not measured." |

**What stays unknown.** Whether the router or the modem holds the queue: both are behind the gateway address. Whether a
real call froze: the test only shows that an upload can cause it. Uploads of other devices, without router counters.
The speed of the line, when this computer, its Wi-Fi or the server is slower than the line.

## 2. The server

### 2.1 Public endpoints

| Service | Accepts an upload from another program? | Limits | Plain HTTP? | Result |
|---|---|---|---|---|
| M-Lab, ndt7 | **Yes, with duties.** "You are welcome to utilize the M-Lab platform by integrating" a client [W2]; the policy covers "integration developers" [W1] | At most 4 automated tests per day, at random times [W1]; 10 s per test [W4]; bytes: none stated | Yes: the Locate service returned `ws://` and `wss://` upload addresses [W5]. The specification text describes TLS [W4] | **Usable with the duties below** |
| Cloudflare `speed.cloudflare.com/__up` | No permission found. It is the default of Cloudflare's own module [W7]. The site terms forbid use that is not "expressly authorized" [W8] | unknown | unknown (default is HTTPS) | Not usable |
| OVH `proof.ovh.net` | It offers iperf3 ports and a browser test [W9]. Its terms link gives 404: terms unknown | one iperf3 test per port [W9] | iperf3 is plain TCP; an HTTP upload is unknown | Not usable |
| LibreSpeed public list | 23 servers of different operators. Terms of each: unknown [W10] | unknown | all are listed with HTTPS | Not usable. The software can be self-hosted |
| Public iperf3 list | Different operators, no terms on the page [W11] | one test at a time | plain TCP | Not usable |
| Ookla Speedtest | Provider pages gave 403. A copy of its licence allows personal use of Ookla's own program only [W12] | unknown | unknown | Not usable |
| thinkbroadband (the download default) | unknown (pages gave 403) | unknown | unknown | Not usable |

**Duties for M-Lab** [W1] [W2]:

1. The user gives informed consent, with links to the policies. Repeated tests need consent.
2. At most 4 tests per day for one client: the sum of all paths and all restarts. Random times.
3. The developer publishes a privacy policy that agrees with M-Lab's, and shows that it follows the GDPR. No
   such policy was found in this repository. The policy also has an indemnity clause. **The owner must read it.**
4. A commercial program must contribute to M-Lab. If linkwatch can count as one is not checked.
5. The client stops when the service answers 204 (its limit is reached). M-Lab can block a client.

### 2.2 The three ways

| | A. Public service (M-Lab) | B. The user names a server | C. A small linkwatch receiver on another computer |
|---|---|---|---|
| Work for the user | One consent | Runs `ndt-server` on a Linux computer outside the home [W6] | Installs linkwatch on a second computer |
| Measures the internet uplink | Yes | Yes, when the server's line is faster | **Not in the same home**: only the LAN and Wi-Fi. Outside the home: yes, but it needs an open port |
| Useful for | Most users | Users with a rented server | "Is the Wi-Fi the narrow part?" |
| Privacy | Data is public [W3] | Only the server's owner sees it | Stays at home |
| Cost for linkwatch | Consent, daily limit, Locate call, policy | The client only | A new network service to secure and maintain |

Not in this plan: a passive check while the router's counters show an upload. It needs UPnP and an upload by chance.

### 2.3 The protocol: ndt7, not the HTTP POST of the task

- The task counts "bytes written". The kernel can hold up to 4 MB of written bytes by default [W13]. At
  5 Mbit/s that is more than 6 s of data, so the speed is too high. A POST that stops before its `Content-Length` gets no
  valid reply. The server must report the bytes that it received.
- ndt7 sends random WebSocket messages for at most 10 s. The server reports its counters during the test
  (`TCPInfo.BytesReceived`, `ElapsedTime`) [W4]. Rule: **no server counter, no speed.**
- WebSocket needs a new mask key for each message, so the program must XOR each byte [W14]: cheaper than TLS (estimate).
- Plain `ws://` only, as for the download (`https_unsupported` in `crates/lw-speed/src/lib.rs`): `lw-tls` exists only
  for the features `cve` and `alerts`. The content is random, so plain text shows no user data.

## 3. The load

### 3.1 Bytes and time

Limits: 10 s, 50 MiB (52.4 MB), 2 tests per day and path. All values are calculated, without protocol overhead.

| Uplink | One test | One path, 30 days (60 tests) | Note |
|---|---|---|---|
| 5 Mbit/s | 6.3 MB | 0.38 GB | |
| 20 Mbit/s | 25 MB | 1.5 GB | |
| 42 Mbit/s and more | 52.4 MB | 3.1 GB (maximum) | the byte limit ends the test early |

The line is full for at most 20 s per day and path. The download test (every 6 h, 50 MiB) can use 6.3 GB per path in
30 days. **A known limit:** above about 60 Mbit/s the byte limit ends the test before 5 useful ticks. The page then
shows the speed, but not the delay. The user can raise `max_bytes`; at 100 Mbit/s a full test needs 125 MB.

**CPU on a Raspberry Pi: not measured.** Estimate: small below 100 Mbit/s, because there is no TLS and the buffer is
fixed. The stored `cpu_pct` is the average of all cores every 10 s. It hides one full core. Task U7 measures it.

### 3.2 When a test must not run

| Condition | How linkwatch knows | Action |
|---|---|---|
| Metered path | **It does not know.** No code reads a "metered" mark. So the user lists the allowed paths; an empty list means none | no test |
| Guest path or phone hotspot | The path is not on the session network (`on_session_lan`, `crates/lw-run/src/target_watch.rs`). A guest network that was there at the start looks normal: only the path list protects it | no test |
| Open incident, and 60 s after it | `open_incident()` in `crates/lw-store/src/evidence/mod.rs` | wait |
| "Bad now" mark in the last 10 min | the mark event | wait |
| Live call or other load | Own interface counters, or the router's WAN upload, above 1 Mbit/s (mean of 30 s). **A call on another device is invisible without router data** | wait |
| Another speed test in the last 2 min | the speed-test flag | wait |
| 18:00 to 24:00 | clock. More own tests in the evening blind the evening check (M6, `stages/masking.rs`) | no test |
| `light` profile (one tick in 5 s) | config. One test gives at most 2 useful ticks | no test |
| Canary run (the always-on mode, [design 0417](EVIDENCE-AND-CANARY.md)) | It is the normal service. The upload is off, as in each new install | only if the user turned it on |

"Wait" means: try again after 10 min, at most 6 times. Then skip this test and log the reason. The time of the last
test must survive a restart; today's schedule (`next_speed_test`) starts again 60 s after each restart. The limit of
1 Mbit/s is an estimate: a video call sends about that much or more.

## 4. Data

Two main optional fields in `SpeedResult` (`crates/lw-model/src/model/speed.rs`):

| Field | Meaning | Absent |
|---|---|---|
| `direction` | `up`; an unknown value reads as "other" and is not judged | `down` |
| `up_mbps` | upload speed from the server's counter | no upload speed |

`mbps` and `mbps_all` stay absent in an upload: an old reader puts each `mbps` into the **download** median.

| Reader and session | Result |
|---|---|
| Old reader, new session | It shows a test without a speed. The load window still counts (`bytes`, `secs`). Its download delay also includes the upload ticks: a known limit |
| New reader, session with `down` only | The same report as today, plus "Upload was not measured". Findings and golden files do not change |
| Old program, new config | It refuses the new keys (`deny_unknown_fields`). The downgrade note must say so |

- **No new field in `Sample`.** The core knows the window of an upload from its record. It moves the ticks of that
  window from the download list to the upload list. A test without a record stays in today's list.
- `url` holds the user's server, or the constant `mlab`. It never holds the access token or the M-Lab machine name,
  because that name shows the region. The guest view already removes `url`.
- Also optional: `cpu_core_max_pct`, the busiest core during the test. As in ADR 0024, an absent value is unknown, never
  good: without it, rows 9 to 13 of section 5.3 stay "possible".

## 5. Rules

### 5.1 Numbers for one test

- **Idle**: median of the ticks in the 60 s before the test, same path. **Loaded**: ticks of the test without the
  first 2 s and without late ticks.
- **Gateway rise** (G): loaded minus idle delay to the gateway.
- **Rise behind the gateway** (B): the same for "internet minus gateway", taken in the same tick.
- The page shows idle, download and upload side by side, never as one number.

### 5.2 Limits (all are estimates; U5 puts them in `limits` with these reasons)

| Limit | Value | Reason |
|---|---|---|
| Rise that counts | > 100 ms | The value of the download rule (`BUFFERBLOAT_RTT_RISE_MS`). The task's name `BLOAT_MIN_MS` does not exist |
| Fewest loaded ticks | 5 | A median of fewer ticks follows one bad tick |
| Warm-up | 2 s | TCP needs time to fill the queue |
| Firm finding | 3 tests on 2 days | One test can meet another upload in the home |
| Host at its limit | busiest core ≥ 90 %, or a late tick | The host then sets the speed |

### 5.3 State table (the first row that matches decides)

| # | State | Statement | Advice |
|---|---|---|---|
| 1 | Not enabled, path not listed or metered (**case 4**) | "Upload was not measured" | none |
| 2 | The server does not answer or refuses (**case 3**) | An error in the speed table. No outage, no finding | none; for a user's server: "check the server" |
| 3 | Both paths lose the internet during the test | The load incident of today (A15, `host_and_network`). No delay statement | as today |
| 4 | Only the tested path loses it | The rule of today (A14, A15b). No delay statement | as today |
| 5 | The host is at its limit | "At least N Mbit/s: this computer was the limit." Delay not judged | none |
| 6 | Fewer than 5 loaded ticks (**the test ended early**) | Speed only, if the server sent a counter. Delay not judged | none |
| 7 | The gateway answers, but the internet does not, in more than half of the ticks | "Answers stopped, or came later than 900 ms": possible only | none |
| 8 | The gateway does not answer, and the internet delay rises > 100 ms | "The delay rises, the place is unknown" | cable test first |
| 9 | G > 100 on Wi-Fi | **Queue in the own Wi-Fi**; a router with a full CPU looks the same. Says nothing about the line | closer, cable, 5 GHz. **No SQM** |
| 10 | G > 100 on a cable | "Place unknown: this computer, the cable or the router" | none |
| 11 | B > 100, and the ISP hop answers without a rise | "The queue starts after the first provider hop." Possible only | none: SQM may not help |
| 12 | B > 100, G ≤ 100 | `f_bufferbloat_up`: **queue in the router or the modem** | SQM in the router, set to the measured upload speed |
| 13 | G + B > 100, but neither alone | "The delay rises, the place is not clear" | cable test |
| 14 | Other | "The delay did not rise" | none |

**Confidence.** Rows 5 to 14 judge download and upload separately. Rows 9 and 12 are firm after 3 tests on 2 days with the same row,
before that "possible". Findings have no confidence field today, so the message code carries it (`f_bufferbloat_up_possible`).
When one path is on a cable and one is on Wi-Fi, the cable path decides about the line.
**Row 9 before row 12.** If the Wi-Fi is the narrow part, the line behind it never fills. Then the test proves nothing
about the line, good or bad.
**No blame.** No row sends an ask to the provider. The queue of row 12 is in the home. Row 11 names a place, not a
fault: the test server or its network can also be the narrow part. SQM is the known remedy for a queue in front of a
slow line [W15].

### 5.4 The same error exists on master for the download

`f_bufferbloat` (`analyze/detect.rs`) compares only the internet delay. It does not read the gateway delay, which the
report already has (`loaded_gw_rtt_med`). The support ask `sqm_or_bridge_mode` (`pack_rules/asks.rs`) also appears for
each load incident without a delay value, and it can go to the provider. The router advice `router_bufferbloat`
(`crates/lw-router/src/advice.rs`) uses another limit, 80 ms. So a user with slow Wi-Fi can read "turn on SQM" today.

## 6. Privacy

**Off by default.** Each new install and each upgrade starts without uploads.

| Who | What it sees |
|---|---|
| M-Lab | Public IP address, date and time, speed, TCP data, User-Agent; it also runs a traceroute back. It publishes the data and says that there is no way to keep a result out [W2] [W3] |
| The user's own server | The same values, but only its owner sees them |
| The provider and others on the way | The server's address and random bytes |

- The body is random: no file, no name, no session data. The User-Agent is `linkwatch/<version>` only.
- M-Lab needs its own consent key next to `enabled`. The page names "public IP address" and "published" before the
  user agrees. Without the key, the program does not contact M-Lab, also not the Locate service.

Config (all new, in `[speed.upload]`): `enabled = false`, `paths = []`, `server = ""` (a `ws://` address or `mlab`),
`mlab_consent = false`, `max_bytes`, `duration_s`, `per_day = 2`.

## 7. Build plan

Each task fails its check on master. `crates/lw-speed/src/lib.rs` (639 lines) and the old long functions must not grow.

| Task | Size | Content | Pass/fail check | Files |
|---|---|---|---|---|
| U1 | m | Place of the queue for the **download** (rows 8 to 13), one limit for finding and ask | A Wi-Fi session where the gateway delay rises too: the SQM ask must be absent. Master gives it | `lw-core/src/analyze/{detect,limits}.rs`, new `analyze/queue_place.rs`, `lw-core/src/pack_rules/asks.rs`, `lw-router/src/advice.rs`, golden files with each change explained |
| U2 | s | Fields `direction`, `up_mbps`, `cpu_core_max_pct`; ticks go to the upload list by window | A session with one upload record: the download median and delay do not change | `lw-model/src/model/speed.rs`, `lw-core/src/analyze/{ingest,accs}.rs`, `ingest/record.rs`, `testdata/compat/` |
| U3 | m | ndt7 upload client, plain `ws://`, bound to the path | A local fake server: byte limit, time limit, no answer, early close, no counter gives no speed | new `lw-speed/src/upload.rs`, `ws.rs`, tests |
| U4 | m | Config, schedule, all conditions of 3.2, the busiest core | One table test per row of 3.2; the last test time survives a restart | `lw-config/src/config.rs`, new `lw-run/src/upload_task.rs`, `lw-sense/src/host.rs`, `testdata/compat/config-keys.txt` |
| U5 | m | Rules of section 5 for the upload | A table test with one case per row of 5.3; the scenarios 1 to 4 of the task | `lw-core/src/analyze/{queue_place,limits}.rs`, `stages/iface_report.rs` |
| U6 | m | M-Lab: consent, Locate call, 4 tests per day for all paths | Without consent: no connection at all. The fifth test of a day does not run, also after a restart. 204 gives no retry | new `lw-speed/src/locate.rs`, `lw-run/src/upload_task.rs`, privacy policy in `docs/` |
| U7 | s | Measure the CPU on a Raspberry Pi with the user's own server | A table in this document: Mbit/s, busiest core, late ticks. It passes if there is no late tick at the byte limit | this document |
| U8 | m | All surfaces: speed table, findings, Markdown, support pack, EN and UK text, bindings, `dist`, CHANGELOG, docs | The page shows the five sentences of section 1 in both languages; `npm run check` passes | `src/web/ui/`, `crates/lw-support-report/`, `docs/`, `CHANGELOG.md` |

Order: U1 (useful alone), U2, U3, U4, U5, U7, U6, U8. Paths that start with `lw-` are in `crates/`. U6 starts only after
D2 is "yes"; U8 can ship without U6. A task that changes a type commits its ts-rs bindings; UI code and `dist` are in U8.

## 8. Decisions for the owner

| # | Question | Options | Recommendation and reason |
|---|---|---|---|
| D1 | Which server? | a) the user's own server only; b) a first, then M-Lab with consent; c) own linkwatch receiver; d) no upload test | **b.** One client serves both. M-Lab is the only public service found whose terms allow it. An own server alone helps few users. c does not measure the line from the same home |
| D2 | Do you accept the M-Lab duties: a published privacy policy, the indemnity clause, public IP addresses of users? | a) yes, before U6; b) no: then D1 becomes a | **a, after you read the policy [W1].** I cannot judge the legal risk. Nothing before U6 depends on it |
| D3 | How often and how much? | a) 2 per day and path, 50 MiB, not in the evening; b) 4 per day, as the download; c) only by a button | **a.** Two paths then use exactly the M-Lab limit of 4, and the evening check stays valid. At most 3.1 GB per path in 30 days |
| D4 | Correct the SQM advice for the download first (U1)? | a) yes, now, as its own task; b) together with the upload | **a.** The advice can be wrong today, and U1 needs no server. It changes some golden files on purpose |
| D5 | How to protect a metered path? | a) the user lists the allowed paths; b) read the "metered" mark of NetworkManager over D-Bus | **a.** It is safe when nothing is known. b is a new dependency, and other network managers do not have this mark (not checked) |

## 9. Sources (read 2026-12-22)

- [W1] M-Lab Acceptable Use Policy, last updated 2025-07-15: <https://www.measurementlab.net/aup/>.
- [W2] M-Lab developer page: <https://www.measurementlab.net/develop/>. [W3] M-Lab privacy policy: <https://www.measurementlab.net/privacy/>.
- [W4] ndt7 specification: <https://github.com/m-lab/ndt-server/blob/main/spec/ndt7-protocol.md>.
- [W5] Locate API: <https://github.com/m-lab/locate/blob/main/USAGE.md>. One GET over plain HTTP gave 4 servers. No test ran.
- [W6] `ndt-server` README (Linux, plain ndt7 port): <https://github.com/m-lab/ndt-server>. [W7] Cloudflare speed test module: <https://github.com/cloudflare/speedtest>.
- [W8] Cloudflare website terms, effective 2025-08-01: <https://www.cloudflare.com/policies/terms/>.
- [W9] OVH test server: <https://proof.ovh.net/>. [W10] LibreSpeed list: <https://librespeed.org/backend-servers/servers.php>.
- [W11] iperf3 list: <https://iperf.fr/iperf-servers.php>.
- [W12] Ookla: <https://www.speedtest.net/about/eula> gave 403. The copy is from a Linux distribution, not from Ookla.
- [W13] `tcp_wmem`: <https://docs.kernel.org/networking/ip-sysctl.html>. [W14] RFC 6455, section 5.3: <https://www.rfc-editor.org/rfc/rfc6455#section-5.3>.
- [W15] Bufferbloat project: <https://www.bufferbloat.net/projects/bloat/wiki/What_can_I_do_about_Bufferbloat/>.

Not checked: a real upload to any server; the CPU cost; the behaviour of M-Lab from a network with IPv6 only; Tele2
(timeout); if a queue in the Wi-Fi driver delays the gateway probe as much as the internet probe on each driver.
