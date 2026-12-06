# Audit: collector and analyzer (2026-12)

Scope: `lw-sense`, `lw-run`, `lw-live`, `lw-store`, `lw-check` (collector) and `lw-model`,
`lw-core`, `lw-session` (analyzer). Method: read the code; no build, no run. Owner rules for this
audit: a Wi-Fi-only session (one path) is a first-class case; memory growth (0238) is low.

Marks: **CONFIRMED** = the path is traced in the code end to end. **PLAUSIBLE** = the code allows
it, but a part depends on timing or on the kernel and is not proven.

## 1. Wi-Fi only: what one path can and cannot conclude

| Conclusion | One Wi-Fi path | Evidence that replaces Ethernet |
|---|---|---|
| Line or ISP access (`IspDown`) | Yes: the gateway answers through the same radio, the ISP hop does not | Gateway vs ISP hop per tick; public address change (0225) |
| Internet beyond the ISP (`WanDown`) | Yes, when the hop answers; upstream when the hop is unknown (ADR 0009) | Per-hop trace on the incident (0226) |
| DNS (`DnsDown`) | Yes: addresses answer, names do not | Resolver classes (0224) |
| DHCP (`NoIp`) | Yes | DHCP server change event |
| AP sent the client away | Yes: deauth or disassoc reason, `by_ap`, timeout | MLME listener (exists) |
| Router reboot | Yes, with router telemetry | UPnP uptime (exists) |
| Radio vs router (`LanDown`) | **No** | Signal, busy channel, failed tx, beacon loss, MCS (0223); AP reason codes; router uptime |
| Measuring host vs network | Partly | Host samples, overrun, driver reset, scan; their timing must be exact (F3, F4) |

Today the analyzer discards the first five rows for one path (F1, F2). These are the largest gaps.

## 2. Findings, ranked

**F1. A single path always gets cause `SinglePath`; the layer evidence is lost. High. CONFIRMED.**
- `crates/lw-core/src/analyze/stages/cross_path.rs:140-142`: `decide()` returns `SinglePath` when
  `comparable == 0`, whatever the episode state is.
- `crates/lw-core/src/classify.rs:272-273`: the live verdict is `SinglePath` when fewer than 2 paths.
- `crates/lw-core/src/verdict/single.rs:95-133`: the headline then gives a count and "add a second
  path"; `crates/lw-router/src/advice.rs:397` gives no advice for `SinglePath`.
- Scenario: Wi-Fi only; the gateway 192.0.2.1 answers every tick; the known ISP hop 198.51.100.1
  stops for 10 min (`IspDown`). Report: "Single monitored path had 1 incident(s); add a second
  path…". The data proves "line or ISP access". The alert says only "single_path".
- Only `masking.rs:60-66` reads the state of a `SinglePath` episode (the M16 hop-unknown count).

**F2. Weak or busy Wi-Fi blinds incidents that the gateway proves are beyond the radio. High. CONFIRMED.**
- `crates/lw-core/src/analyze/attribution/blinding.rs:30-63`: one Wi-Fi path, no independent
  evidence, busy ≥ 70 % or signal ≤ −75 dBm → `Line` is blinded and a `Network` finding becomes
  `Inconclusive`. The episode state is not checked.
- Scenario: Wi-Fi only at −78 dBm; 5 min `WanDown` while the gateway answers every tick in 4 ms.
  The radio carried those replies, so the radio did not cause the outage. Result today:
  `inconclusive`, flip text "a second path … would show". A user without a cable gets no answer.
- The rule is right for `LanDown` and `Degraded`; it is wrong for `IspDown`, `WanDown`, `DnsDown`.

**F3. Host stalls are counted as network stalls: the overrun flag is on the wrong tick. High. CONFIRMED.**
- `crates/lw-run/src/tick.rs:34-56`: `overrun` = this tick started > 1.5 periods after the last
  tick start. A stall inside the probe phase of tick N delays the start of tick N+1, so N+1 gets
  `overrun = true`; tick N keeps `false`.
- `crates/lw-core/src/analyze/ingest.rs:288-302`: `record_stall` excludes `own.any()` (speed
  test, scan) but not `s.overrun`. So even a flagged tick with a slow RTT is a network stall.
- `ingest.rs:207` and `crates/lw-run/src/tick/overrun.rs` trust the flag for the degraded window
  and the live hold, so tick N (2500 ms RTT, or a timeout) feeds them as network data.
- Scenario: the host freezes 2.5 s at 0.3 s into tick N (USB reset, swap). The gateway reply
  waits in the socket; tick N reads it with RTT ≈ 2200 ms, `overrun: false` → one "network stall"
  (`stall_events`). Tick N+1 is fine but `overrun: true`. On a loaded host the stall finding
  blames the network for the host. A timeout in tick N is hidden by the 3-tick debounce.

**F4. Driver reset, roam and channel change are stamped at poll time, but matched with 5–15 s windows. High. CONFIRMED.**
- `crates/lw-sense/src/host.rs:414-425`: `DriverReset` = ifindex differs at the host poll
  (`host_s` = 30 s default). The event time is the poll time, up to 30 s after the reset.
- `crates/lw-core/src/analyze/attribution/limits.rs:27`: `DRIVER_RESET_MAX_OFFSET_S` = 5 s.
  `stages/facts.rs:97` takes `alert ts − episode start`. A reset 1 s before an outage, polled 20 s
  later, has offset 21 s: the strong observer cause is not applied; the network is blamed.
- `crates/lw-run/src/wifi_tasks.rs:42-51`: `Roam`, `Reconnect`, `ChannelChange` come from the
  station poll (`wifi_s` = 30 s). Windows: roam −10/+5 s, channel −15/+5 s
  (`stages/windows.rs:19-23`). A 4 s outage from a roam is matched only when the poll falls
  within 5 s after its end.
- `crates/lw-sense/src/wifi/mod.rs:208-238`: the MLME listener parses disconnect and channel switch,
  not `NL80211_CMD_ROAM` or `NL80211_CMD_CONNECT`, which give the exact time.
- Task 0220 adds more reset signals per host sample with the same +5 s rule: it inherits F4.

**F5. Event time is the writer time, not the time of the observation. Medium. PLAUSIBLE.**
- `crates/lw-store/src/writer.rs:224`: `ts: self.now()` and `mono_ns: mono_ns()` are set when the
  writer writes the line. Samples carry their tick time `t`; events do not.
- The writer runs batches on `spawn_blocking` with fsync every 5 s. A slow disk delays the events
  that matter most (host trouble) by seconds; `hop::event_first` then orders them after samples
  they preceded, and the 5 s windows (`CARRIER_LOSS`, `CLOCK_JUMP`, `DRIVER_RESET`) miss them.
- Fix shape: the sender stamps `at` and `mono_ns`; the writer keeps them (needs 0237 rule).

**F6. Self-traffic rate uses the nominal tick, and a counter read error becomes a spike. Low. PLAUSIBLE.**
- `crates/lw-core/src/analyze/ingest.rs:273-276` divides the byte delta by `opts.tick_s`; after a
  skipped tick the delta covers 2 s, so the rate doubles and a normal tick looks like own load.
- `crates/lw-sense/src/link.rs`: `read_u64` returns 0 on error; the next good read gives a delta
  of the full counter (saturating only on the way down). One tick is then "own traffic".

**F7. DNS servers from the global resolv.conf are probed on every path. Low. PLAUSIBLE.**
- `crates/lw-run/src/tick.rs:281`. With a VPN or a per-link resolver (systemd-resolved stub
  skipped as loopback), the Wi-Fi path probes a server it cannot reach → false `DnsDown`.

**F8. `operstate` "unknown" means link down forever. Low. PLAUSIBLE.**
- `crates/lw-sense/src/link.rs:24-28`: `up` needs `operstate == "up"`. Some drivers report
  `unknown` while they pass traffic; the path is then `LinkDown` for the whole session.

Not findings (checked): ICMP, TCP and DNS reply matching (seq, token, question echo); torn last
line in `lw-session/src/live.rs` (left for the next refresh); write loss counting in `lw-store`.

## 3. Open tasks compared

- 0220 (scan listener, soft reset): useful, but after F4, else its new events miss the window.
- 0223 (station details): the only evidence for radio vs router on one path. High for Wi-Fi only.
- 0224, 0225, 0226: line and DNS evidence without a cable. Good for Wi-Fi only; after F1.
- 0237 (format rule): needed before F5 adds fields to events.
- 0172 and 0236 overlap: do 0236 (it covers 0172), then close 0172.
- 0178 (property test for the stall hold): do after F3; F3 changes what the hold reads.
- 0152 (tests for FAILURE-SCENARIOS rows): after F1–F4, so the rows test the fixed rules.
- 0261: a surface mismatch, not a data defect; medium.
- 0238 (memory bound): low, by the owner.
- 0219, 0221, 0222, 0227, 0235, 0239: not needed for collector or analyzer quality now.
  0221 (Ethernet PHY) has no value for Wi-Fi-only users.

## 4. Proposed queue

New tasks: 0281 (F1), 0282 (F2), 0283 (F3), 0284 (F4), 0285 (F5), 0286 (F6–F8).

1. 0281 + 0282: one-path layer cause and masking (one branch; same headline and golden files).
2. 0283: overrun on the stalled tick.
3. 0284: exact event time for driver reset, roam, connect, channel change.
4. 0237, then 0285: observation time on events.
5. 0223: station details (radio vs router on one path).
6. 0236 (close 0172), then 0178 and 0152.
7. 0220, 0224, 0225, 0226 (one feature slot per wave).
8. 0286 and 0261.
9. Later: 0238 and the rest of section 3.

Not done in this audit: `lw-check`, `wifi/netlink.rs` attribute parsing, `lw-store` recovery and
duplicate `seq`, `stages/incidents.rs`, `lw-run/src/summary.rs`. No finding was reproduced in a
test; each new task asks for a test that fails on master.
