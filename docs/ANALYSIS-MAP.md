# Analysis map: what the analysis does and what influences what

This map describes the code at base commit `b573cb0`. The code can change after this commit.
It adds no rule. A rule lives in the code and in the docs below. This file points to the code.

Read first (this map does not repeat them):

- Stage table and the rule "network-caused": [ARCHITECTURE.md](ARCHITECTURE.md) §3.1.
- Detective: inputs, suspects, thresholds, masking rules M1–M16:
  [INCIDENT-ATTRIBUTION.md](INCIDENT-ATTRIBUTION.md) (§6a, §10).
- Methods per signal: [DIAGNOSTICS-METHODS.md](DIAGNOSTICS-METHODS.md). Observer cases H1–H43:
  [HOST-ISOLATION-SCENARIOS.md](HOST-ISOLATION-SCENARIOS.md). Failure cases:
  [FAILURE-SCENARIOS.md](FAILURE-SCENARIOS.md). Advisor: [ADVISOR.md](ADVISOR.md).
- Decisions: [ADR 0002](adr/0002-layer-verdict-and-attribution.md) (verdict and attribution),
  [ADR 0009](adr/0009-unseen-isp-hop-is-upstream-not-line.md) (unseen ISP hop).

Cite format: `path.rs:function`. Paths start under `crates/`, without that prefix.
Values are the values at the base commit.

## 1. Pipeline

1. Raw signals. Sensors write records through the store; the run loop owns them.
   - Probes (gateway, ISP hop, internet ICMP, TCP, DNS): `lw-run/src/tick.rs:probe_iface`.
   - Link and carrier: `lw-sense/src/link.rs:read`. Driver reset (ifindex change):
     `lw-sense/src/link.rs:observe`.
   - Wi-Fi station and channel load: `lw-run/src/wifi_tasks.rs:wifi_blocking`. Scan:
     `lw-run/src/wifi_tasks.rs:wifi_scan_blocking`.
   - Host (CPU, memory, throttle, clock, power-save): `lw-sense/src/host.rs:evaluate`, run by
     `lw-run/src/observer.rs:host_blocking`.
   - Router telemetry and LAN count: `lw-run/src/observer.rs:router_loop`, `lan_loop`.
   - Speed test: `lw-run/src/background.rs:speed_loop`.
2. Tick timing: suspend, clock jump, `overrun` flag: `lw-run/src/tick/timing.rs:overrun`.
3. Sample and path state: `lw-core/src/classify.rs:PathClassifier::feed` calls `instant_state`, then the
   Degraded window, then the debounce. The result is `Sample::state` (instantaneous, not debounced):
   `lw-run/src/tick.rs:tick_loop`.
4. Live layer verdict: `lw-core/src/classify/cross_path.rs:verdict` over the debounced states, then
   `lw-run/src/tick/overrun.rs:verdict` (hold over late ticks).
5. Live consumers of the live verdict: alerts `lw-run/src/tick/outage_alert.rs:decide` and
   `lw-notify/src/on.rs:run_loop`; live snapshot `lw-live/src/lib.rs`; the web headline.
6. Load a session: `lw-session/src/lib.rs:load`, live: `lw-session/src/live.rs:refresh`.
   Optional replay of the classifier: `lw-core/src/analyze/reclassify.rs:Reclassifier`.
7. Analyzer stages in order, `lw-core/src/analyze/engine.rs:Analyzer::report`:
   `lw-core/src/analyze/ingest.rs:push` -> `lw-core/src/analyze/stages/episodes.rs:finalize` -> `lw-core/src/analyze/stages/shared_wan.rs:add_shared_load` (added after the base commit) -> `lw-core/src/analyze/stages/cross_path.rs:analyze` (layer
   verdict of each episode, calls `classify::verdict_of`; `RouterOrBeyond` without the proof, ADR 0027) -> `lw-core/src/analyze/stages/facts.rs:attribute` (facts, then
   `lw-core/src/analyze/attribution.rs:attribute`) -> `lw-core/src/analyze/stages/context.rs:annotate` -> `lw-core/src/analyze/stages/iface_report.rs:build`
   -> `lw-core/src/analyze/stages/incidents.rs:merge` -> `lw-core/src/analyze/stages/telemetry.rs:router_report` ->
   `lw-core/src/analyze/stages/observer.rs:assess` -> `lw-core/src/analyze/stages/masking.rs:session_blinds`, `cap_polluted` ->
   `lw-core/src/analyze/stages/summary.rs:assemble`.
8. The one rule "counts as network-caused": `lw-core/src/analyze/mod.rs:Episode::is_network_caused`.
9. Headline: `lw-core/src/verdict/mod.rs:headline` (and `basis`, `Basis::headline`). It is the only maker.
10. Surfaces:
    - CLI and Markdown: `lw-core/src/analyze/markdown.rs`, `lw-core/src/analyze/export.rs:with_headline`.
    - Web report: `lw-web/src/api/report.rs:build_report` (passes the live verdict).
    - Support pack: `lw-support-report/src/lib.rs:pack_headline`.
    - Advisor: `lw-router/src/advice.rs:evaluate` (reads the live snapshot, not the report).
    - Preflight advice: `lw-check/src/readiness.rs:assess`.

## 2. Influence table

Columns: what changes, where, named constant. "path state" is `PathState`. "layer" is `Verdict`.
"attr" is `Attribution`. "Config" values are defaults of `lw-model/src/classify_cfg.rs`.

| Signal | What it changes | Where | Constant = value |
|---|---|---|---|
| Carrier, link up, present | `LinkDown`; wired path leaves the layer verdict after a delay | `lw-core/src/classify.rs:instant_state`, `takes_part_in_verdict` | `WIRED_LINK_LOSS_WINDOW_S` = 15 s |
| No IPv4 or no gateway | `NoIp`; network cause "DHCP" | `lw-core/src/classify.rs:instant_state`; `lw-core/src/analyze/attribution/network.rs:router_and_link_hints` | none |
| Internet ICMP or TCP answer | any answer: path works (`Ok`, `DnsDown`) | `lw-core/src/classify.rs:instant_state` | none |
| No internet probe left the host | `Unknown` (not measured; ADR 0012 rule 7, task 0500) | `lw-core/src/classify.rs:instant_state` | none |
| Gateway reply lost | `LanDown`, only after the gateway answered once in the run; a gateway not measured never | `lw-core/src/classify.rs:instant_state` (`gw_seen`) | none |
| Gateway replies of the session | none, or under the share: session blind M17 (a limit line, no fault); headline `gateway_silent` in place of a "healthy" sentence | `lw-core/src/analyze/iface.rs:GatewayReplies::silent`; `lw-core/src/analyze/stages/masking.rs:gateway_silent_blind`; `lw-core/src/verdict/gateway_silent.rs` | `GATEWAY_REPLY_MIN_SHARE` 0.5, `GATEWAY_REPLY_MIN_TICKS` 30, `GATEWAY_SILENT_MIN_PROBES` 5 |
| ISP hop reply lost | `IspDown` if the hop is known, else `WanDown` | `lw-core/src/classify.rs:instant_state`, `without_unseen_hop`; known per run: `lw-core/src/analyze/hop.rs:HopKnown` | none (ADR 0009) |
| Internet loss in window | `Degraded` | `lw-core/src/classify/loss_window.rs:LossWindow::degraded` | `DEGRADED_LOSS_PCT` = 2 %, `PARTIAL_LOSS_WEIGHT` = 0.5, `DEFAULT_WINDOW_TICKS` = 30 |
| Gateway loss in window | `Degraded`; zero if the gateway never answered in the window | same | `MIN_LOST_GW_PROBES` = 2 |
| Evidence in window | `Degraded` needs enough counted ticks | same | `MIN_EVIDENCE_TICKS` = 5, `EVIDENCE_WINDOW_DIVISOR` = 2 |
| Gateway RTT median | `Degraded` | same | `DEGRADED_GW_RTT_MS` = 50 ms |
| Internet RTT median | `Degraded` | same | `DEGRADED_NET_RTT_MS` = 150 ms |
| State must hold | debounce before a transition | `lw-core/src/classify/debounce.rs:Debounce::feed` | `DEFAULT_DEBOUNCE_TICKS` = 3 |
| Run of `Unknown` ticks mid-run | holds the state, then `Unknown` (host fault: no down time; task 0503) | `lw-core/src/classify/debounce.rs:Debounce::feed` | `unknown_hold_ticks`: 2 TCP periods (2 x `tcp_s`: 10 s default, 60 s at `tcp_s` 30, up to 2 days at the largest `tcp_s`), at least `MIN_UNKNOWN_HOLD_TICKS` = 10 |
| DNS failure count | `DnsDown` only from the Nth failure in a row; cleared by carrier loss | `lw-core/src/classify/dns.rs:DnsMemory::record`, `for_state` | `DNS_FAILS_TO_COUNT` = 2 |
| DNS server of the tick | one DNS round for all paths in one tick; each path picks its server of that round; the router server is the gateway of that path | `lw-run/src/tick/dns_slot.rs:DnsRound::ask` | none |
| DNS answers per server (session, all paths) | finding `f_dns_server_dead` for a server with no answer while another answered; a lost query counts only in state `ok`, `degraded` or `dns_down`, not under own load or on a late host; no verdict, episode, incident or alert reads it | `lw-core/src/analyze/ingest/record.rs:record_dns`; `lw-core/src/analyze/detect.rs:dns_server_findings` | `MIN_DNS_SERVER_QUERIES` = 10 |
| Own scan, scan tail, speed test | classifier: no new outage, DNS loss ignored, tick not counted for Degraded | `lw-core/src/classify/scan_tail.rs:ScanTail::feed`, `lw-core/src/classify.rs:PathClassifier::feed` | `SCAN_TAIL_HOLD_S` = 3 s |
| Own scan, speed test | attr suspect `Scan`, `SpeedTest` (strong) | `lw-core/src/analyze/attribution/candidates.rs:own_load` | `SCAN_BASE_S` 2, `SCAN_MAX_S` 12, `SPEEDTEST_BASE_S` 5, `SPEEDTEST_MAX_S` 30 (s) |
| Own heavy traffic | attr suspect `SelfTraffic`; stalls counted apart; Degraded run excluded | `lw-core/src/analyze/ingest/record.rs:record_self_traffic`; `lw-core/src/analyze/attribution/candidates.rs:own_load` | `Opts::self_traffic_bps` 10e6, `self_traffic_pps` 2000 (`lw-core/src/analyze/opts.rs`); `SELF_TRAFFIC_BASE_S` 5, `SELF_TRAFFIC_MAX_S` 30 |
| Late tick (`overrun`) | live: verdict held; attr suspect `Overrun`; trust | `lw-run/src/tick/timing.rs:overrun`; `lw-run/src/tick/overrun.rs:OverrunHold::verdict`; `lw-core/src/analyze/attribution/candidates.rs:own_load` | `OVERRUN_PERIODS` 1.5, `RTT_OVER_TIMEOUT_MIN_MS` 50, `RTT_OVER_TIMEOUT_FRAC` 0.05, `MAX_HELD_OVERRUN_TICKS` 5, `STALL_CLEAR_ON_TIME_TICKS` 5, `OVERRUN_STRONG_SHARE` 0.5 |
| Slow RTT without loss | a stall (not an outage, not a verdict input) | `lw-core/src/analyze/ingest/record.rs:record_stall` | `Opts::stall_gw_ms` 200, `stall_net_ms` 500 |
| Signal dBm (median, episode ±60 s) | network hint "weak signal"; blinds router and line | `lw-core/src/analyze/stages/facts.rs:incident_facts`; `attribution/network.rs:wifi_quality_hints`; `attribution/blinding.rs:apply_masking` | `WEAK_SIGNAL_DBM` = −75; `SIGNAL_WINDOW_S` = 60 |
| Signal dBm (session median) | headline "weak Wi-Fi"; support pack counts a Wi-Fi symptom | `lw-core/src/verdict/mod.rs:layer_sentence`; `lw-support-report/src/lib.rs:build_pack` | `lw_core::limits::is_weak_signal` (`WEAK_SIGNAL_DBM` = −75, `<=`) |
| Channel busy % (median) | network hint "busy channel"; blinds router and line | `lw-core/src/analyze/stages/facts.rs:incident_facts`; `lw-core/src/analyze/attribution/busy.rs:of` | `BUSY_CHANNEL_PCT` = 70 |
| Channel busy % against its usual level (ADR 0025) | the same blind from all readings, the same hint only from readings without our own load, not for a fault proven beyond the router or that a cable had too; note `c_busy`; finding `f_busy_raised` | `lw-core/src/analyze/busy.rs:usual_busy_levels`, `busy_times`; `lw-core/src/analyze/attribution/busy.rs:of`; `lw-core/src/analyze/busy/finding.rs:harmful` | `lw-core/src/analyze/busy/limits.rs`: `RAISED_FLOOR_PCT` 20, `RAISED_RATIO` 2, `RAISED_MIN_MINUTES` 5, `USUAL_MIN_MINUTES` 30, `OUTAGE_PART` 0.5, `OWN_LOAD_BPS` 125 000 |
| Channel RX % (median of the readings that know it) | finding "airtime saturation" with a high busy %; an unknown share is not counted and proves nothing | `lw-core/src/analyze/detect.rs:airtime_finding` | `BUSY_FINDING_PCT`, `RX_BUSY_FINDING_PCT` = 30 |
| Host CPU | finding and trust "caution"; no suspect | `lw-core/src/analyze/stages/observer.rs:findings`, `observer_trust` | `CPU_ALERT_PCT` = 85 |
| Host temperature | finding only; not in the key findings of an `isp` or `landlord` pack | `lw-core/src/analyze/stages/observer.rs:findings`; `lw-core/src/pack_rules/host_notes.rs:is_finding_for` | `TEMP_ALERT_C` = 75 |
| Throttle or undervoltage | attr suspect `Throttling` (weak); trust | `lw-core/src/analyze/stages/facts.rs:incident_facts`; `lw-core/src/analyze/stages/observer.rs:observer_trust` | `THROTTLE_MAX_S` 15; `THROTTLED_POLLUTED_SHARE` 0.1; `HOST_NEAR_BEFORE_S` 30, `HOST_NEAR_AFTER_S` 15 |
| Low memory | attr suspect `LowMemory` (weak) | same | `LOW_MEMORY_MAX_S` = 15 |
| Wi-Fi power-save | suspect `PowerSave` (weak); session blind M4; trust | `lw-core/src/analyze/attribution/candidates.rs:host_faults`; `lw-core/src/analyze/stages/masking.rs:power_save_blind`; `lw-core/src/analyze/stages/observer.rs:observer_trust` | `POWER_SAVE_MAX_TICKS` 2; `POWER_SAVE_BLIND_PCT` 5 %; on only with a reading "on" of that interface in [start − `HOST_NEAR_BEFORE_S`, end] (task 0496) |
| Suspend gap | attr suspect `Suspend` (confirmed); session blind M9 | `lw-run/src/tick/timing.rs:TickClock::start`; `lw-core/src/analyze/attribution/candidates.rs:host_faults`; `lw-core/src/analyze/stages/masking.rs:monitor_gap_blind` | `SUSPEND_WINDOW_S` 10; explains at most `SUSPEND_RECOVER_MAX_S` 30 s, never rounded up by `OBSERVER_RATIO` (task 0496); live limit `CLOCK_STEP_S` = 2 s (`lw-run/src/tick/limits.rs`) |
| Monitor restart gap | session blind M9; note | `lw-core/src/analyze/stages/masking.rs:monitor_gap_blind`, `lw-core/src/analyze/stages/context.rs:notices` | `START_GAP_MIN_S` = 5 s |
| Clock jump | attr suspect `ClockJump` (strong) | `lw-core/src/analyze/attribution/candidates.rs:host_faults` | `CLOCK_JUMP_WINDOW_S` 5; `CLOCK_JUMP_MAX_S` 5; live limit `CLOCK_STEP_S` = 2 s (`lw-run/src/tick/limits.rs`) |
| Clock of the sessions of a pack | support pack: `ClockSync`, the worst session decides. "Not synchronised" makes the pack `Low`; "unknown" is named, stops `High` and the two-observer claim, and is no fault | `lw-support-report/src/facts.rs:clock_sync`; `lw-core/src/pack_rules/readiness.rs:level` | none |
| Clock not synced | router log not used; blind "clock"; trust "caution" | `attribution/network.rs:collect`, `lw-core/src/analyze/attribution/blinding.rs:apply_masking` | none |
| Driver reset | attr suspect `DriverReset` (strong); the earliest reset of the path from `HOST_NEAR_BEFORE_S` before the run start counts, a later reset is a consequence; the live open run uses the same pick and window | `lw-core/src/analyze/attribution/candidates.rs:host_faults`, `DriverReset::first_for_run`, `DriverReset::is_near_start`, `driver_reset_max_offset_s`; live: `lw-run/src/tick/open_run.rs:facts_of` | lower bound `HOST_NEAR_BEFORE_S` = 30 s before the start; upper bound, cause `gone`: `DRIVER_GONE_MAX_OFFSET_TICKS` = 1.5 ticks (= `OVERRUN_PERIODS`); other or no cause: max(`DRIVER_RESET_MAX_OFFSET_S` = 5 s, 1.5 ticks) |
| DHCP server change | headline sentence before any layer sentence | `lw-security/src/lib.rs:check_gateway_dhcp`; `lw-core/src/analyze/stages/context.rs:is_dhcp_server_change`; `lw-core/src/verdict/evidence.rs:before_layer` | none |
| Router reboot, WAN down, log line | network evidence; contradicts any host suspect; unblinds; headline "router resets" | `lw-core/src/analyze/stages/telemetry.rs:router_events`; `lw-core/src/analyze/stages/facts.rs:incident_facts`; `lw-core/src/verdict/evidence.rs:after_layer` | `UPTIME_RESET_SLACK_S` 30; `ROUTER_REBOOT_WINDOW_S` 60; `ROUTER_WAN_DOWN_WINDOW_S` 30; `ROUTER_LOG_WINDOW_S` 120 |
| AP disconnect, channel change, roam, carrier loss | network evidence (AP side or cable side) | `lw-core/src/analyze/stages/facts.rs:incident_facts`; `lw-core/src/analyze/attribution/network.rs:NetworkSignals::contradicts` | `AP_DISCONNECT_WINDOW_S` 15; `CHANNEL_CHANGE_BEFORE_S` 15; `ROAM_BEFORE_S` 10; `CARRIER_LOSS_WINDOW_S` 5 |
| Other path fails at the same time | episode layer; contradicts host suspects; confidence | `lw-core/src/analyze/stages/cross_path.rs:analyze`, `failing_too` | the outages of the other path cover `CROSS_PATH_OVERLAP_SHARE` = 0.5 of the episode, at least one tick (task 0496) |
| Bad ticks in an episode | dominant state (nearest layer with a share) | `lw-core/src/analyze/stages/episodes.rs:dominant_state` | `NEAR_STATE_SHARE` = 0.25; `Opts::merge_gap_s` 5 |
| Host share of the outage | attr grade | `lw-core/src/analyze/attribution/grade.rs:initial_attribution` | `OBSERVER_RATIO` 0.8; `MIXED_RATIO` 0.1 |
| Speed test and short outage | episode is a load incident, not network | `lw-core/src/analyze/mod.rs:is_load_provoked` | `LOAD_EPISODE_MAX_S` 45 s, `analyze/limits.rs` (see D7) |
| Speed tests of a path | finding `f_speed` (median, number of tests; a failed test does not count); `f_evening_speed` for a cable | `lw-core/src/analyze/detect.rs:median_speed_finding`, `evening_speed_finding` | `EVENING_SPEED_RATIO` 0.6 |
| Degraded share or run | finding `f_degraded`; headline "degraded" only without network incidents | `lw-core/src/analyze/detect.rs:degraded_is_finding`; `lw-core/src/verdict/mod.rs:caveat` | `DEGRADED_SHARE_PCT` 5, `DEGRADED_RUN_S` 300, `DEGRADED_MIN_S` 60 |
| Network incidents of the final episodes, by cause | support pack: which asks apply, Wi-Fi-only and load-only fault, the count and times of the ISP, router and DNS asks (not the counts of the report) | `lw-core/src/pack_rules/layers.rs:LayerIncidents`; `lw-core/src/pack_rules/ask_times.rs:AskTimes`; both read `lw-core/src/analyze/stages/incidents.rs:network_incidents` | `lw-support-report/src/incident_rows.rs`: `MAX_QUOTED` = 5 |
| Wi-Fi outage while a cable stayed up | support pack: it can show a Wi-Fi-only fault unless analyze places it beyond the radio (`dns_down`; or `isp_down`, `wan_down`, except one path with no router proof, ADR 0010). No cable of any session failed then, and a cable was itself proven up for at least 90 % of it, by the rule of the comparison (tasks 0388, 0622). An unproven one needs that cable in another session on a `Same` or `Likely` network (rule 4). A `wifi_problem` one needs only that no cable failed then; the fault needs one such outage | `lw-core/src/pack_rules/wifi_only.rs:wifi_only_episodes`, `:can_disprove`, `:cable_stayed_up`; `lw-core/src/pack_rules/faults.rs:FaultRules::judge`; `lw-core/src/compare/stayed_up.rs:path_stayed_up`; `lw-core/src/analyze/stages/cross_path.rs:Episode::failed_beyond_radio` | `GATEWAY_EVIDENCE_SHARE` 0.95, `MIN_GATEWAY_EVIDENCE_TICKS` 3, `STAYED_UP_MIN_SHARE` 0.9 |
| Network incidents by cause | headline layer: one vote per network incident, the cause of its longest network-caused episode, as the count line (task 0496) | `lw-core/src/verdict/mod.rs:tally`, `lw-core/src/analyze/stages/incidents.rs:incident_spans` | none |
| Beyond-router incidents with hop seen | `UpstreamProblem` headline becomes line or internet | `lw-core/src/verdict/mod.rs:dominant_cause` | `LOCATED_SHARE_MIN` = 1/3 |

## 3. Masking and observer

### 3.1 What makes a finding `inconclusive`

1. Default value: `Attribution::default()` is `Inconclusive`. An episode that no stage graded stays
   inconclusive (`lw-core/src/analyze/attribution.rs`).
2. Per incident, `lw-core/src/analyze/attribution/blinding.rs:apply_masking`. All of these must hold:
   - the attribution is not an observer result;
   - the path is Wi-Fi;
   - no independent evidence: no comparable path, no failing other path (two Wi-Fi paths that are both on
     busy air are one witness, when the router answered none of the others), no trusted router log hit
     (log hit and clock synced), no router reboot or WAN down, no AP disconnect (a timeout alone does not count on a busy channel) or channel change;
   - the channel was much busier than usual (ADR 0025) or busy (`BUSY_CHANNEL_PCT`), or else the signal
     was weak (`WEAK_SIGNAL_DBM`).
     Busy wins; only one cause is named.
   Result: router and line are blinded. `Network`, `NetworkDespiteHost`, `HostAndNetwork` become
   `Inconclusive` with `Confidence::Low`.
3. Clock not synced with a router log hit: a blind "clock" is listed. It does not change the
   attribution alone (same function).
4. Session blinds (`lw-core/src/analyze/stages/masking.rs:session_blinds`) are listed in the report and
   change no episode, except M10:
   M4 power-save, M9 monitor gap, M10 polluted observer, M13 own traffic in the evening,
   M6 own speed tests in the evening, M16 ISP hop unknown (`beyond_router_hop_unknown`),
   M17 gateway silent (`gateway_silent_blind`).
5. M10 is the only session blind with an effect on episodes: `cap_polluted` limits every
   non-observer episode to `Confidence::Medium`.
6. Consumers: `Episode::is_inconclusive` is counted apart (`lw-core/src/analyze/stages/incidents.rs:merge`); the
   headline adds a caveat (`lw-core/src/verdict/mod.rs:caveat`). It is never a network fault.

### 3.2 What stops blame on the network (observer faults)

1. Classifier (live and replay): own scan, scan tail and speed test open no outage and give no
   Degraded evidence; late ticks give no Degraded, DNS or gateway evidence
   (`lw-core/src/classify.rs:PathClassifier::feed`, task 0340).
2. Live loop: late ticks do not change the live verdict for up to `MAX_HELD_OVERRUN_TICKS` ticks.
   After that the verdict carries a host-stall mark and the alert names the host, not the network
   (`lw-run/src/tick/overrun.rs:OverrunHold`, `lw-run/src/tick/outage_alert.rs:outage_msg`). After a held late tick the settle
   window (task 0333) holds the verdict until `2 * (debounce_ticks - 1)` ticks on time came in a
   row, because the debounced states keep the stall that long; a recovery (`AllOk`) shows at once.
   At `MAX_HELD_OVERRUN_TICKS + 2 * (debounce_ticks - 1)` held ticks the verdict shows with the
   host-stall mark. After a late tick, until `debounce_ticks` good ticks on time came in a row, the
   urgent alert goes only for the layer that the ticks on time prove: the debounced states of the
   ticks on time alone fail with that layer for `min_outage_s`, with more evidence ticks than late
   ticks since the start or in the last `min_outage_s` ticks (`lw-run/src/tick/proof_gate.rs:ProofGate`,
   `on_time.rs:OnTimePath`, task 0371). Else no outage alert goes; the shown verdict is not changed.
3. Analyzer, per episode: host suspects in `lw-core/src/analyze/attribution/candidates.rs`: `Scan`, `SpeedTest`, `SelfTraffic`,
   `Overrun`, `Suspend`, `DriverReset`, `Throttling`, `LowMemory`, `PowerSave`, `ClockJump`.
   The grade is in `lw-core/src/analyze/attribution/grade.rs:initial_attribution`:
   - host share ≥ `OBSERVER_RATIO` and not contradicted: `ObserverConfirmed` (strong suspect) or
     `ObserverLikely` (weak);
   - share ≥ `MIXED_RATIO`: `HostAndNetwork`; below: `NetworkDespiteHost`.
   - A suspend explains at most `SUSPEND_RECOVER_MAX_S` (30 s, task 0496) and a driver reset at the
     start at most `DRIVER_RESET_RECOVER_MAX_S` (60 s, task 0502). With one of them as the main
     suspect the share covers the outage only when it is the whole outage (`grade.rs:covers`), so
     `OBSERVER_RATIO` never rounds a second past the bound up to the observer. The live open run
     uses the same bound (`DriverReset::explains_run`). Golden:
     `testdata/golden/synthetic-host-rules` (part C).
4. A contradiction (`lw-core/src/analyze/attribution/network.rs:contradicts`): router side evidence
   contradicts every suspect. Cable side contradicts interface-only or weak suspects. A failing other
   path contradicts a speed test, a scan, power-save, and any weak or interface-only suspect. Own
   traffic needs a failing other path that had no own traffic. AP side evidence contradicts a scan,
   power-save and own traffic.
5. Origin: `lw-core/src/analyze/stages/facts.rs:origin_of`. An observer result gives `IncidentOrigin::Observer`;
   such an incident is counted as observer incident (`lw-core/src/analyze/stages/incidents.rs:merge`).
6. Observer Trust (`lw-core/src/analyze/stages/observer.rs:observer_trust`): `polluted`, `caution` or `clean` from
   power-save, late ticks (`OVERRUN_POLLUTED_PCT` 1, `OVERRUN_CAUTION_PCT` 0.1), throttle,
   clock, own traffic (`SELF_TRAFFIC_MIN_S` 60), observer incidents, CPU.
   Readers across sessions: compare (`lw-core/src/compare/trust.rs:is_polluted`, M15) and the support pack
   (`lw-core/src/pack_rules/layers.rs:counted_sessions`, used by `pack_rules/wifi_only.rs`) take a
   polluted point out when more than one point is compared.
7. Counters of own load: ticks of own load are never stalls (`lw-core/src/analyze/ingest/record.rs:record_stall`) and never
   a Degraded run (`lw-core/src/analyze/ingest.rs:sample`).

## 4. Single path and two paths

| Place | One path | Two or more paths |
|---|---|---|
| `lw-core/src/classify/cross_path.rs:verdict` | `SinglePath` if bad; `AllOk` if not | cross-path layer: `WifiProblem`, `WiredProblem`, `RouterProblem`, `Dns`, `Line/Internet/UpstreamProblem` with the proof that the router answered, else `RouterOrBeyond` (ADR 0027), `Mixed`; needs `MIN_COMPARABLE_PATHS` = 2 known paths |
| Wired path without link | not a "known" path; leaves the verdict | counts for `WIRED_LINK_LOSS_WINDOW_S` (`takes_part_in_verdict`) |
| Path that never had link | takes no part (`lw-core/src/classify/link_facts.rs:VerdictMember`) | an unused port does not make `RouterProblem` |
| `lw-core/src/analyze/stages/cross_path.rs:analyze` | no comparable path: `SinglePath` | `classify::verdict_of` over this path and the others, each with its own router answers; can give `RouterOrBeyond` (ADR 0027) |
| Path that nobody knows in the outage (an unread link and failed probes, or only ticks without a result) | - | not comparable (`lw-core/src/analyze/witness.rs`; live: `VerdictPath::blind`) |
| Attribution confidence (`lw-core/src/analyze/attribution/network.rs:collect`) | `Low` unless the router or AP or cable shows it | `Medium` with a comparable path; `High` with a failing other path |
| Masking (`lw-core/src/analyze/attribution/blinding.rs`) | no independent path: Wi-Fi busy or weak gives `Inconclusive` | a comparable path unblinds |
| Observer confidence (`lw-core/src/analyze/attribution/grade.rs:observer_confidence`) | at most `Medium` | `High` if covers the outage and a comparable path stayed fine |
| Contradiction (`lw-core/src/analyze/attribution/network.rs:contradicts`) | no other path to contradict | other failing path contradicts host suspects |
| Headline layer (`lw-core/src/verdict/mod.rs:basis`) | no network incident: `SinglePath` sentence (`verdict/single.rs`) | no network incident: `AllOk` |
| Support pack (`lw-core/src/verdict/evidence.rs:layer`) | a cable session beside it turns `SinglePath` into `WifiProblem` | not used inside one report |
| Live alert (`lw-run/src/tick/outage_alert.rs:OutageAlert::decide`) | `SinglePath` counts as bad | any verdict but `AllOk`, `Unknown` is bad |

## 5. DOUBT list

Two code paths seem to apply different rules to one thing. Nothing here is fixed.
"Not verified" marks what I did not read in the code.

- **D1. Weak signal: one function, four inputs.** All callers use
  `lw-model/src/limits.rs:is_weak_signal` (`<=`, `WEAK_SIGNAL_DBM` = −75; the core re-exports it in
  `lw-core/src/limits.rs`): `lw-core/src/analyze/attribution/blinding.rs:apply_masking`,
  `lw-core/src/analyze/attribution/network.rs:wifi_quality_hints`, `lw-core/src/verdict/mod.rs:layer_sentence`,
  `lw-core/src/pack_rules/point.rs:is_poor`, `lw-core/src/pack_rules/faults.rs:judge`,
  `lw-router/src/advice.rs:evaluate`. The inputs differ: median at the episode
  (`lw-core/src/analyze/stages/facts.rs:incident_facts`), session median of the first Wi-Fi interface
  (`lw-core/src/verdict/mod.rs:basis`), the session median of a point (`is_poor`), the worst signal over
  sessions (`lw-support-report/src/facts.rs`, field `worst_signal_dbm`, read by `judge`), live average
  (`lw-router/src/advice.rs:evaluate`).
- **D2. Busy channel.** 70 % with `>=` (`lw-model/src/limits.rs`, `BUSY_CONGESTED_PCT`; used by
  `lw-core/src/analyze/attribution/busy.rs:of`), or much busier than usual (ADR 0025). The advisor uses `> 60.0`
  (`lw-router/src/advice.rs:evaluate`, its own `BUSY_CHANNEL_PCT`, with a reason in the code).
- **D3. Host CPU.** The sensor event "high CPU" needs 92 % three times in a row
  (`lw-sense/src/host.rs:evaluate`). The analyzer finding uses 85 %
  (`lw-core/src/analyze/stages/observer.rs:findings`, `CPU_ALERT_PCT`). No analyzer stage reads the
  high-CPU event (grep in `crates/lw-core/src` finds none).
- **D4. Temperature.** Throttled at 95 °C in `lw-sense/src/host.rs:evaluate`; finding at 75 °C in
  `lw-core/src/analyze/stages/observer.rs:findings` (`TEMP_ALERT_C`); advisor at 75 and 85 in
  `lw-router/src/advice.rs:evaluate`. Three scales for one sensor. Whether this is on purpose: not verified.
- **D5. A tick of own load is not the same set in two places.** In the loss window, the DNS memory
  and the outage evidence the classifier skips scan, scan tail and speed test ticks, and late ticks
  (`Sample::overrun`; a late tick does not enter the window at all)
  (`lw-core/src/classify.rs:PathClassifier::feed`, task 0340). For Degraded runs the analyzer also
  skips the tick after a long tick and own traffic (`own_load` in
  `lw-core/src/analyze/ingest.rs:Ingested::sample`). The classifier does not: both rules need analyzer
  options (the tick length, the own-traffic limits) that are not `Classify` keys. So a burst of own
  traffic with partial loss keeps the live window, the live path state and its state changes
  `degraded` for one window (30 ticks). The analyzer drives its own copy of that window
  (`classify::LossWindow`, the type of the classifier itself; tasks 0358, 0372): the same ticks enter it (also a tick
  without link; a late tick does not), a new run empties it, and the same rules count a tick
  (state `ok` or `degraded`, not our scan or speed test) and a lost router probe (only while a
  counted tick in the window answered the router). The analyzer only marks the heavy ticks. While
  the window holds a counted heavy tick with a loss that the window counts now, no `degraded`
  tick counts (`LossWindow::holds_own_loss`). The router rule is per window: a heavy tick before
  the first router answer of a run counts once the answer is in the window. One such tick is
  enough here; the window needs two lost router probes, so the copy can drop more than needed,
  never less. The cost: a real loss run loses up to one window of Degraded time after each such
  tick; its start before the burst still counts.
  Known limit: a heavy tick that raises the window's median RTT above the limit without a lost
  probe does not start the copy, so the `degraded` ticks after it still count as network
  Degraded time.
- **D6. Power-save flag per episode (closed, task 0496).** `power_save_on` is true only when a
  reading of that interface in [start − `HOST_NEAR_BEFORE_S`, end] says "on"
  (`lw-core/src/analyze/stages/facts.rs:incident_facts`, `PowerSaveAcc::on_between`; readings from
  `lw-core/src/analyze/ingest.rs:power_save_reading`). No reading there: unknown, no suspect. The M4
  share (`lw-core/src/analyze/stages/masking.rs:power_save_blind`) counts one stream per interface (the
  one with more readings) and takes the interface with the highest share (`HostAcc::seal_power_save`).
- **D7. Speed test: two limits.** Attribution lets a test explain at most 30 s
  (`lw-core/src/analyze/attribution/limits.rs`, `SPEEDTEST_MAX_S`). The load-incident rule uses
  `LOAD_EPISODE_MAX_S` = 45 s (`lw-core/src/analyze/limits.rs`). Task 0351 named the 45 and gave
  its reason: the two rules answer different questions, and no measurement links them. Both
  values stay. Open: a labelled session could show that one value is wrong.
- **D8. Speed test flag per interface (closed, task 0354).** The test runs on one interface at a
  time (`speed_loop` in `lw-run/src/background.rs`). Since task 0354 only the samples of that
  interface get `speedtest_active` (`TickFacts::stamp` in `lw-run/src/tick/paths.rs`; owner
  2026-12-07): a real outage on the other path stays network evidence. Sessions recorded before
  have the flag on every path of the test window. A known result (review 0371 r1 Opus f3): with
  one shared uplink, a test on `wlo1` that fills the WAN can make `eth0` internet probes time out;
  those ticks are now network evidence on `eth0`, not own activity (accepted by the owner).
- **D9. Live verdict and analyzer use different inputs.** Live: debounced states of this tick
  (`lw-run/src/tick/paths.rs:take_part`). Recorded `Sample::state` is the instantaneous state
  (`lw-run/src/tick/paths.rs:record`). Analyzer: dominant state of each episode and an overlap rule
  (`lw-core/src/analyze/stages/cross_path.rs:analyze`). Both call `classify::verdict_of`, so both can give
  `RouterOrBeyond`; ADR 0027 lists where they differ. The headline lets
  the live verdict win (`lw-core/src/verdict/mod.rs:headline`).
- **D10. Live alert ignores attribution and masking.** `lw-run/src/tick/outage_alert.rs:decide` raises an
  urgent alert for a failing live verdict (not `AllOk`, not `Unknown`). A Wi-Fi drop that the analyzer
  later calls `Inconclusive` still alerts. Only the host-stall mark and the alert gate soften it. Whether
  this is on purpose: not verified.
- **D11. Late ticks in live counters.** The classifier reads `Sample::overrun` for the loss
  window, the DNS memory and the evidence; only the debounce takes late ticks as normal (task
  0343). Live `down_s` adds all bad debounced ticks
  (`lw-run/src/tick.rs:update_live_path`). The analyzer calls such outages observer incidents. How the web
  shows live `down_s`: not verified.
- **D12. Literals outside a `limits` module** (AGENTS.md asks for named constants there):
  `lw-sense/src/host.rs:evaluate` (0x0f, 95 °C, 92 %, 95 %). The suspend and clock-step limit of
  `lw-run/src/tick/timing.rs:start` is now `CLOCK_STEP_S` in `lw-run/src/tick/limits.rs`.
  `lw-support-report/src/points.rs`: resolved by tasks 0348 and 0367 (named constants in
  `lw-core/src/pack_rules/limits.rs`; one availability band `GOOD_AVAILABILITY_PCT` = 99.9 in
  `lw-model/src/limits.rs`, owner 2026-12-07). Module-local constants, not `analyze::limits`:
  `lw-core/src/analyze/stages/masking.rs`, `observer.rs`, `episodes.rs` (`NEAR_STATE_SHARE`, used by
  `dominant_state`), `context.rs`, `windows.rs`.
- **D13. Retry rate 60.** One function, `lw-core/src/limits.rs:is_high_retry_rate` (`HIGH_RETRY_PER_MIN`):
  `lw-core/src/analyze/detect.rs:iface_wifi_findings`, `lw-core/src/pack_rules/point.rs:is_degraded`,
  `lw-core/src/pack_rules/faults.rs:judge`. Loaded RTT 150 ms is
  `pack_rules::limits::SLOW_LOADED_RTT_MS` (tasks 0348, 0367); it equals `DEGRADED_NET_RTT_MS` but is a
  loaded value, not a median.
- **D14. Router event windows.** 120 s for a log line (`lw-core/src/analyze/stages/windows.rs:13`), 60 s for a reboot
  (`lw-core/src/analyze/stages/windows.rs:32`), 30 s for WAN down (`lw-core/src/analyze/stages/windows.rs:34`). The comment gives a reason for the reboot
  window only; the other two: not verified.
- **D15. A comment that disagrees with code.** `lw-core/src/verdict/mod.rs:28` says "`Mixed`"; the
  enum value is `HostAndNetwork` (`mixed` is a serde alias, `lw-core/src/analyze/attribution.rs`).

- **D16. A short router outage inside a long Wi-Fi outage (known limit, review 0496 r1 f2).** The
  other path counts only when it fails for at least `CROSS_PATH_OVERLAP_SHARE` (half) of the episode
  (`lw-core/src/analyze/stages/cross_path.rs`). Example: `wlo1` `lan_down` for 1000 s, `eth0`
  `lan_down` for the first 450 s. The `wlo1` episode is `wifi_problem`, the `eth0` episode
  `router_problem`, and the incident is named by its longest network episode (`wlo1`). The headline
  and the count line say Wi-Fi; the 450 s router outage shows only in the episode list. Golden:
  `testdata/golden/synthetic-host-rules` (part A). A change needs an owner decision.
- **D17. Support pack over sessions that overlap in time (known limit, review 0496 r1 f4).** The tally
  (`lw-core/src/verdict/mod.rs:tally`) groups the episodes of all joined sessions into incidents; the
  count line sums the incident counts of each session. One failure seen by two overlapping sessions
  is one vote in the tally and two in the count line. Sessions of one host do not normally overlap.
- **D18. Live driver reset with another failing path (known limit, review 0502 r1 f2).** The live
  open run (`lw-run/src/tick/open_run.rs:facts_of`) blames a driver reset of a path on the observer
  and ignores the other paths. The report treats the reset as contradicted when another path fails
  too (`HostAndNetwork`). Example: `wlo1` reset at the start, `wlo1` and `eth0` both `lan_down`
  for 40 s. Report: `HostAndNetwork` 39/1. Live: the `wlo1` run is `observer`; the `eth0` run is
  still `network`, so the Now view counts the failure.
- **D19. The reason of an IPv4 tick that was not measured is not kept (known limit, review 0500 r1 f3).**
  A tick whose IPv4 probes all failed on the host (`fd_limit`, `permission`, ...;
  `lw-run/src/tick/local_error.rs:drop_local`) is recorded as `unknown` with no probe result, so
  the analyzer cannot say later that the measuring host failed. IPv6 has an observer note for this
  (ADR 0012 rule 7); IPv4 has none. A count field in `Sample` (`lw-model/src/model.rs`) or a new
  host alert kind would keep it; both reach the frozen analyzer, so they need an owner decision.
  The time is never counted as OK and never blamed on a layer.

Count: 19 items.
