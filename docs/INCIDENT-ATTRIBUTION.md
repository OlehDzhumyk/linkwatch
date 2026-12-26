# Incident Attribution ("Detective")

> Status: implemented. Rules: `crates/lw-core/src/analyze/attribution.rs` and the directory
> `crates/lw-core/src/analyze/attribution/`. Facts and `Episode.origin`:
> `crates/lw-core/src/analyze/stages/facts.rs`. Session-wide limits:
> `crates/lw-core/src/analyze/stages/masking.rs`. Rows of section 10 that are not marked
> **Implemented** are design only. Audience: maintainers and agents that change the analyzer.

## 1. Problem

Before the detective, every outage episode got `origin = Observer` when **any** host flag was near it (scan,
speed test, own traffic, late ticks, suspend, throttling, low memory, driver reset), with a few
"unless another path or the router log confirms it" exceptions. That was:

- **too lenient** when a small host effect hides a real network fault: one late tick in a 40 s<!--lim: none-->
  outage makes the whole outage "the observer's fault" and removes it from the network totals;
- **too aggressive** when a host effect could not have caused the symptom at all: a Wi-Fi scan
  next to an Ethernet-only outage, or a driver reset that came 20 s<!--lim: none--> *after* the outage began;
- **opaque**: the report does not say *why* an incident was excluded, or what would change it.

The host collector also sends the alerts `thermal_throttle` and `undervoltage`. The detective
does not read them: it reads `HostSample.throttled`.

## 2. Principle

A host problem explains an incident only when it is **able** to produce this symptom on this
path (capability), is **strong enough** for this duration (dose), came **first** (timing), and
nothing independent **contradicts** it (counter-evidence). Each incident gets an explicit
evidence list and a graded result, never a silent exclusion.

## 3. Inputs per incident (`IncidentFacts`)

Stage `attribute` (`stages/facts.rs`) builds them from data that every session already records. No
new measurements. `start` and `end` are those of the episode. The windows are named constants in
`stages/windows.rs`.

| Field | Source |
|---|---|
| `role`, `duration_s`, `ticks` (bad ticks), `tick_s` | episode |
| `own` (`OwnTicks`): `scan`, `scan_tail`, `speedtest`, `self_traffic`, `overrun` | bad ticks of the episode with that effect (own traffic includes the merge gap before; `scan_tail` is the tail after our scan; a late tick includes the tick after a long tick); `speedtest` also counts the ticks of a speed test on another path that shares the WAN (stage `shared_wan`, task 0541; key order task 0544): the strongest key that both paths have decides: the public address (STUN, class `public` only), then the gateway MAC hash (link events of one run), then the default gateway address. A path without a key shares nothing. Limit: the MAC hash is in a link event only after a change of the gateway neighbour, and STUN is off by default, so most sessions use the gateway address |
| `own.overrun_ms` | wall time of the late bad ticks: each the monotonic gap (`Envelope.mono_ns`) from the line before it in the same run, at least one tick (not for the tick right after a long bad tick of the same episode: the two gaps already cover the wall span), at most `OVERRUN_TICK_MAX_TICKS` ticks; a step of the wall clock does not move it (task 0350) |
| `suspend_near` | `SuspendGap` event in `[start − 10 s, end + 10 s]`<!--lim: SUSPEND_WINDOW_S, SUSPEND_WINDOW_S--> |
| `driver_reset` (`DriverReset { offset_s, cause }`) | first `HostAlert driver_reset` for this iface in `[start − 30 s, end + 15 s]`<!--lim: HOST_NEAR_BEFORE_S, HOST_NEAR_AFTER_S-->: `offset_s` = seconds from `start` (negative = before); `cause` = its cause (`gone` has the exact time: the interface went away; `index_change`, `other`, none for old files; task 0334) |
| `throttled_near`, `low_memory_near` | `HostSample.throttled` / `HostAlert low_memory` in `[start − 30 s, end + 15 s]`<!--lim: HOST_NEAR_BEFORE_S, HOST_NEAR_AFTER_S--> |
| `clock_jump_near` | `ClockJump` event within ±5 s<!--lim: CLOCK_JUMP_WINDOW_S--> |
| `power_save_on` | a Wi-Fi power-save reading of this iface was on in `[start − 30 s, end]`<!--lim: HOST_NEAR_BEFORE_S-->; a reading on only before or after that window does not count (task 0496) |
| `clock_unsynced` | a host sample of the session said that the clock was not synchronized |
| `other_failed` (`OtherFailure { iface, role, self_traffic }`) | other interfaces whose outages together cover at least 50 %<!--lim: CROSS_PATH_OVERLAP_SHARE--> of this one, and at least one tick (stage `cross_path`, task 0496): a short blip on another path does not name the layer of a long outage; also a wired path that lost its link shortly before |
| `comparable_paths` | other interfaces that had link for the whole episode |
| `router_hit` | imported router (DOCSIS) log line within ±120 s<!--lim: ROUTER_LOG_WINDOW_S--> |
| `router_reboot_near`, `router_wan_down_near` | router telemetry: uptime went back within ±60 s<!--lim: ROUTER_REBOOT_WINDOW_S--> / WAN down within ±30 s<!--lim: ROUTER_WAN_DOWN_WINDOW_S--> |
| `ap_disconnect` | `WifiDisconnect` by the AP or by timeout within ±15 s<!--lim: AP_DISCONNECT_WINDOW_S--> |
| `channel_switch_near`, `channel_switch_hint` | `ChannelChange` on this iface in `[start − 15 s, end + 5 s]`<!--lim: CHANNEL_CHANGE_BEFORE_S, CHANNEL_CHANGE_AFTER_S-->: `near` only with an exact time; `hint` also for a change that only a poll saw (matched by its poll window) |
| `roam_near` | `Roam` on this iface in `[start − 10 s, end + 5 s]`<!--lim: ROAM_BEFORE_S, ROAM_AFTER_S--> (also one that only a poll saw) |
| `carrier_loss_near` | `LinkChange` carrier 1 → 0 on this iface within ±5 s<!--lim: CARRIER_LOSS_WINDOW_S--> |
| `no_ip` | episode state `no_ip` |
| `signal_dbm`, `busy_pct` | median Wi-Fi signal and channel busy share within ±60 s<!--lim: SIGNAL_WINDOW_S--> |
| `beyond_router_proven` | the router answered in the bad ticks of an outage beyond it (`classify::proves_beyond_router`, ADR 0010) |

## 4. Suspects: what each host effect can explain

`scope` = which paths it can break. `max` = the longest stretch of an outage it can explain.
`strength` = how sure we are when it fully covers the outage.

| Suspect | Scope | Explains (seconds) | Strength | Notes |
|---|---|---|---|---|
| `scan` (own off-channel scan) | this Wi-Fi iface only | `own.scan·tick` + the larger of 2 s<!--lim: SCAN_BASE_S--> and `own.scan_tail·tick` (a tail without scan ticks: the tail only), max 12 s<!--lim: SCAN_MAX_S--> | strong | cannot touch Ethernet |
| `speed_test` (own) | all paths (shares the WAN) | `own.speedtest·tick + 5 s`<!--lim: SPEEDTEST_BASE_S-->, max 30 s<!--lim: SPEEDTEST_MAX_S--> | strong | a provocation, not a fault: with other paths failing too it is a **load incident** (network weakness under load) |
| `self_traffic` (host's own load) | this iface only | `own.self_traffic·tick + 5 s`<!--lim: SELF_TRAFFIC_BASE_S-->, max 30 s<!--lim: SELF_TRAFFIC_MAX_S--> | strong | other path without own traffic failing = counter-evidence |
| `overrun` (late ticks) | all paths | `own.overrun_ms` as seconds | strong if ≥ 50 %<!--lim: OVERRUN_STRONG_SHARE--> of ticks, else weak | each late tick explains its wall time (a 2.8 s freeze at a 1 s tick: 2.8 s<!--lim: none, none, none-->), at most 3.5 ticks<!--lim: OVERRUN_TICK_MAX_TICKS-->; no gap known: one tick (task 0350) |
| `suspend` | all paths | at most 30 s<!--lim: SUSPEND_RECOVER_MAX_S--> (the recovery after resume; task 0496) | confirmed | the host was not running; it covers an outage only when the bound covers all of it (no round-up by `OBSERVER_RATIO`), so the rest of a longer outage is network evidence |
| `driver_reset` | this iface only | at most 60 s<!--lim: inline--> (`DRIVER_RESET_RECOVER_MAX_S`, twice the suspend bound; task 0502), **only if** offset ≤ max(+5 s, +1.5 ticks)<!--lim: DRIVER_RESET_MAX_OFFSET_S, DRIVER_GONE_MAX_OFFSET_TICKS--> (cause `gone`: ≤ +1.5 ticks<!--lim: DRIVER_GONE_MAX_OFFSET_TICKS-->, `DRIVER_GONE_MAX_OFFSET_TICKS`; task 0335) | strong | later = a consequence, not the cause (noted); as `suspend`, it covers an outage only when the bound covers all of it |
| `throttling` | all paths | max 15 s<!--lim: THROTTLE_MAX_S--> | weak | throttling causes late ticks; alone it is a hint |
| `low_memory` | all paths | max 15 s<!--lim: LOW_MEMORY_MAX_S--> | weak | |
| `power_save` | this Wi-Fi iface only | whole outage **only if** ≤ 2 ticks<!--lim: POWER_SAVE_MAX_TICKS--> | weak | power-save adds latency and 1–2 missed beacons, not long full loss |
| `clock_jump` | all paths | max 5 s<!--lim: CLOCK_JUMP_MAX_S--> | strong | the wall clock was stepped (`ClockJump`); tick timing around it is not trustworthy |

`host_explained_s` = the largest explained value of the suspects that apply and are **not
contradicted** (capped at the duration); see section 6 for the exact rule. Ratio
`r = host_explained_s / duration_s`. All numbers are named constants in
`crates/lw-core/src/analyze/attribution/limits.rs`; section 6a lists them.

## 5. Counter-evidence (independent of the host)

A counter-evidence item applies to a suspect only when the suspect **could not** have caused
it:

- **Other path failed** (`other_failed` non-empty) — counts against suspects with scope "this
  iface only" (`scan`, `self_traffic` when the other path had no own traffic, `driver_reset`,
  `power_save`), against every **weak** suspect (`throttling`, `low_memory`, weak `overrun`: a
  hint does not outweigh an independent path), and against `speed_test` (→ load incident). It
  does **not** count against strong all-path suspects (`suspend`, strong `overrun`,
  `clock_jump`): those break every path at once.
- **Router log line** (`router_hit`, only when the clock was synchronized), **router reboot** and
  **router WAN down** — count against every suspect.
- **AP disconnect** (`ap_disconnect`, the AP sent deauth or the association timed out) —
  counts against `scan`, `power_save`, `self_traffic`. A channel change with an exact time counts
  the same way; a lost carrier on a wired path counts against iface-only and weak suspects.

## 5a. Network causes (hints)

When the network is (partly) at fault, the detective also names the most likely network
element. Several can apply; the list is ordered strongest first. The ones marked *independent*
are counter-evidence like the router log (section 5).

| Cause | Signal | Independent | Counts against |
|---|---|---|---|
| `router_log` | imported DOCSIS log line ±120 s<!--lim: ROUTER_LOG_WINDOW_S--> | yes | every suspect |
| `router_reboot` | the WAN uptime went back (UPnP `NewUptime` is the uptime of the WAN connection: a **WAN reconnect**, not a router reboot; task 0541), reset time ±60 s<!--lim: ROUTER_REBOOT_WINDOW_S--> | yes; alone it gives `medium`, not `high` | every suspect |
| `router_wan_down` | router reports WAN/PHY down ±30 s<!--lim: ROUTER_WAN_DOWN_WINDOW_S--> | yes | every suspect |
| `ap_disconnect` | AP deauth or association timeout ±15 s<!--lim: AP_DISCONNECT_WINDOW_S--> | yes | `scan`, `power_save`, `self_traffic` |
| `channel_switch` | `ChannelChange` on this iface (−15 s … +5 s)<!--lim: CHANNEL_CHANGE_BEFORE_S, CHANNEL_CHANGE_AFTER_S--> | yes, with an exact time; a change that only a poll saw is only a hint (last in the list) | `scan`, `power_save`, `self_traffic` |
| `carrier_loss` | `LinkChange` carrier 1 → 0 on this wired iface ±5 s<!--lim: CARRIER_LOSS_WINDOW_S--> | yes | iface-only and weak suspects |
| `roam` | `Roam` on this iface (−10 s … +5 s)<!--lim: ROAM_BEFORE_S, ROAM_AFTER_S--> | no (the client decides; H22) | — |
| `dhcp` | episode state `no_ip` | no | — |
| `weak_signal` | median signal ≤ −75 dBm<!--lim: WEAK_SIGNAL_DBM--> ±60 s<!--lim: SIGNAL_WINDOW_S--> | no | — |
| `busy_channel` | median channel busy ≥ 70 %<!--lim: BUSY_CHANNEL_PCT--> ±60 s<!--lim: SIGNAL_WINDOW_S-->; or the channel was much busier than usual (a *busy time*, below; ADR 0025) and nothing proves the fault beyond the router, and no path without radio failed too | no | — |

Observer results carry no network causes.

**Busy time** (`analyze::busy`, ADR 0025; task 0636). The usual level of a channel is the median over
the minutes of the session on this channel (`usual_busy_levels`), with at least 30 minutes<!--lim: ANOMALY_MIN_MINUTES--> of
readings. A busy time starts at 20 %<!--lim: BUSY_ANOMALY_FLOOR_PCT--> or at twice the usual level, the larger one. Readings in the
time of our own load (speed test, scan, traffic, or no traffic counters) do not count for the cause. They count
for the blind: full air hides the router and the line, whoever sends (`b_busy_own`). An outage is in a busy time when at
least half of it, with 60 s<!--lim: SIGNAL_WINDOW_S--> on each side, is. The text has both numbers and says "a likely reason": it
is a hint, never a proof, and it names no source of the load. The shortest length and the other
limits: `crates/lw-core/src/analyze/busy/limits.rs`.

## 6. Result

```text
Attribution = network | network_despite_host | host_and_network | observer_likely | observer_confirmed | inconclusive
Confidence  = high | medium | low          (network results: independence; observer results: see below)
```

`inconclusive` is not a step of the decision below. Masking (section 10) sets it after the
decision, with confidence `low`.

Decision, in this order:

1. No suspect applies → `network`.
2. Strongest applicable suspect `S` (confirmed > strong > weak), ratio `r`, counter `C`
   (any counter-evidence that applies to `S`).
3. With `C`:
   - `S` is `speed_test` → `host_and_network` (the *load incident*: the host provoked it and the
     network failed under that load; see the mapping table for how it is counted).
   - `S` strong or confirmed and `r ≥ 0.1`<!--lim: MIXED_RATIO--> → `host_and_network`.
   - otherwise → `network_despite_host`.
4. Without `C`:
   - `r ≥ 0.8`<!--lim: OBSERVER_RATIO-->: `observer_confirmed` when `S` is confirmed or strong, `observer_likely` when weak.
   - `0.1 ≤ r < 0.8`<!--lim: MIXED_RATIO, OBSERVER_RATIO--> → `host_and_network`.
   - `r < 0.1`<!--lim: MIXED_RATIO--> → `network_despite_host`.

**Rule for `host_s` (`host_explained_s`).**
- `host_s` is the maximum `explains_s` over the candidates that independent evidence does
  **not** contradict. A contradicted suspect never raises it.
- If the main suspect is contradicted, its own value still decides the grade (the ratio `r` is
  taken from `max(non-contradicted, main)`), because it is the strongest hint.
- `host_and_network` reports `network_s = duration − host_s`. When the main suspect is contradicted, the
  reported `host_s` is capped at `duration − tick`, so a `host_and_network` result never shows
  `network_s = 0`<!--lim: none-->. If the cap leaves `host_s = 0`<!--lim: none--> (a one-tick outage), the result is
  `network_despite_host`.
- Without contradiction `host_and_network` has `r < 0.8`<!--lim: OBSERVER_RATIO-->, so `network_s > 0.2 · duration`<!--lim: 1-OBSERVER_RATIO-->.
- The only `host_and_network` with `network_s = duration` is the **load incident** (`speed_test`
  contradicted by another failing path): the host provoked it and the network really failed
  under that load, so `host_s` keeps the speed-test value and `network_s = duration` by design.
- `network_despite_host` reports `host_s` as what the host could have explained, and
  `network_s = duration`.

Confidence of `observer_likely` and `observer_confirmed` (the main suspect is not contradicted):
- `high`: the main suspect is `strong` or `confirmed`, it explains the whole outage
  (`explains_s ≥ duration`), and a comparable path had link and stayed fine
  (`comparable_paths > 0`<!--lim: none--> and `other_failed` empty).
- `medium`: the main suspect is `strong` or `confirmed`, but it covers only part of the outage
  (for example 25 late ticks of 30), or no comparable path stayed fine (single path, or the
  other path failed with its own traffic or in a suspend).
- `low`: the main suspect is `weak` (`observer_likely`).

Confidence of `network`, `network_despite_host` and `host_and_network`:
- `high`: another path failed, a router log line, a router reboot or WAN down, an AP disconnect
  or a channel change with an exact time (Wi-Fi), or a lost carrier (wired).
- `medium`: another path was comparable (had link) and stayed fine.
- `low`: single path, nothing independent; also every `inconclusive`.

Later stages can only lower it to `medium`: Observer Trust `polluted` (M10) and an episode cut by a
monitor gap (M9a), not for observer results.

### 6a. Thresholds and why

All values live in `crates/lw-core/src/analyze/attribution/limits.rs`, except where a row names
another place. "Engineering estimate" means there is no measured source: the value is a judgement and can be tuned.

| Constant | Value | Reason |
|---|---|---|
| `MIN_TICK_S` | 0.2 s<!--lim: MIN_TICK_S--> | Guard against a zero or tiny tick length. Engineering estimate. In `analyze::limits` (`crates/lw-core/src/analyze/limits.rs`); read it through `tick_floor`, which the whole analyzer uses. |
| `SCAN_BASE_S` | 2 s<!--lim: SCAN_BASE_S--> | A scan keeps the radio off-channel for a few seconds in total. Engineering estimate. It is the allowance after the last scan tick: bad ticks in the measured scan tail (`classify::limits::SCAN_TAIL_HOLD_S`) replace it when they are longer, and a tail without scan ticks gets no base. |
| `SCAN_MAX_S` | 12 s<!--lim: SCAN_MAX_S--> | A full multi-band scan rarely blocks the link longer. Engineering estimate. |
| `SPEEDTEST_BASE_S` | 5 s<!--lim: SPEEDTEST_BASE_S--> | The line stays loaded a while after the last bad tick. Engineering estimate. |
| `SPEEDTEST_MAX_S` | 30 s<!--lim: SPEEDTEST_MAX_S--> | Longest plausible disturbance by one speed test. Engineering estimate. |
| `SELF_TRAFFIC_BASE_S` | 5 s<!--lim: SELF_TRAFFIC_BASE_S--> | Queues need seconds to drain after heavy own traffic. Engineering estimate. |
| `SELF_TRAFFIC_MAX_S` | 30 s<!--lim: SELF_TRAFFIC_MAX_S--> | Longest plausible disturbance by own traffic. Engineering estimate. |
| `THROTTLE_MAX_S` | 15 s<!--lim: THROTTLE_MAX_S--> | Throttling is only a hint. Engineering estimate. |
| `LOW_MEMORY_MAX_S` | 15 s<!--lim: LOW_MEMORY_MAX_S--> | Low memory is only a hint. Engineering estimate. |
| `CLOCK_JUMP_MAX_S` | 5 s<!--lim: CLOCK_JUMP_MAX_S--> | A clock step distorts about one short window. Engineering estimate. |
| `DRIVER_RESET_MAX_OFFSET_S` | 5 s<!--lim: DRIVER_RESET_MAX_OFFSET_S--> | A reset later than this is a consequence of the outage. Engineering estimate. For causes other than `gone` the window is never less than `DRIVER_GONE_MAX_OFFSET_TICKS` ticks: the next tick stamps the alert, so at a 5 s tick a reset at the start shows at +5 s<!--lim: none, none--> plus the wake jitter (task 0335). |
| `DRIVER_GONE_MAX_OFFSET_TICKS` | 1.5 ticks<!--lim: DRIVER_GONE_MAX_OFFSET_TICKS--> | An "interface gone" alert is stamped by the next tick after the timer wake: about one tick and a few ms after the start. Two ticks or later is a consequence (an adapter pulled during the outage). The value is `classify::limits::OVERRUN_PERIODS`, the same late-tick margin; a const assert keeps it between 1 and 2 ticks<!--lim: inline, inline--> (tasks 0334, 0335). |
| `POWER_SAVE_MAX_TICKS` | 2 ticks<!--lim: POWER_SAVE_MAX_TICKS--> | Power-save loses a few beacons (beacon interval about 102 ms, IEEE 802.11<!--lim: none, none-->), not a long full loss; the 2-tick<!--lim: POWER_SAVE_MAX_TICKS--> limit is an engineering estimate. |
| `OVERRUN_TICK_MAX_TICKS` | 3.5 ticks<!--lim: OVERRUN_TICK_MAX_TICKS--> | One late tick explains at most this wall time (owner decision 2026-12-07). A freeze blinds about 3 ticks<!--lim: none-->; the bad ticks on time after it are real network evidence, so a longer freeze does not explain them. No floor in seconds. An alias of `analyze::limits::MAX_SAMPLE_INTERVAL_TICKS`, the bound at which `ingest` stops reading a gap as one interval, so the two cannot drift apart (task 0350). |
| `OVERRUN_STRONG_SHARE` | 0.5<!--lim: OVERRUN_STRONG_SHARE--> | Late ticks are strong when they are at least half of the bad ticks. Engineering estimate. |
| `WEAK_SIGNAL_DBM` | −75 dBm<!--lim: WEAK_SIGNAL_DBM--> | Common rule of thumb for unreliable Wi-Fi. Engineering estimate. In `lw_model::limits` (`crates/lw-model/src/limits.rs`); a signal at or below it is weak. |
| `BUSY_CHANNEL_PCT` | 70 %<!--lim: BUSY_CHANNEL_PCT--> | Little air time is left at or above this. Engineering estimate. An alias of `lw_model::limits::BUSY_CONGESTED_PCT` (task 0361). |
| `OBSERVER_RATIO` | 0.8<!--lim: OBSERVER_RATIO--> | A host effect at 80 %<!--lim: OBSERVER_RATIO--> or more of the outage counts as covering it. Engineering estimate. |
| `MIXED_RATIO` | 0.1<!--lim: MIXED_RATIO--> | Below 10 %<!--lim: MIXED_RATIO--> a host effect is noise. Engineering estimate. |
| `SUSPEND_RECOVER_MAX_S` | 30 s<!--lim: SUSPEND_RECOVER_MAX_S--> | A suspend explains at most this much of an outage near it (task 0496). After resume the host re-associates to the access point and renews its DHCP lease, a few seconds each. Bad ticks after the bound are network evidence: an ISP line that is down after resume is not the host's fault. Engineering estimate. The bound is exact, so `OBSERVER_RATIO` does not round it up. |
| `DRIVER_RESET_RECOVER_MAX_S` | 60 s<!--lim: inline--> | A driver reset at the start explains at most this much of the outage (task 0502). The kernel re-probes the adapter and loads its firmware (a USB adapter re-enumerates), then the host re-associates and renews its DHCP lease: the recovery after a resume, so the code sets it to twice `SUSPEND_RECOVER_MAX_S`. Bad ticks after it are network evidence. Engineering estimate. As for a suspend, `OBSERVER_RATIO` does not round it up. |
| `CROSS_PATH_OVERLAP_SHARE` | 0.5<!--lim: CROSS_PATH_OVERLAP_SHARE--> | Another path counts as failing too only when its outages cover at least this share of the episode, and at least one tick (task 0496). The layer verdict of the episode takes the state of that path, so a 4 s<!--lim: none--> router blip on the cable inside a 600 s<!--lim: none--> Wi-Fi outage must not name the router. Engineering estimate. In `analyze::limits` (`crates/lw-core/src/analyze/limits.rs`). |

### Mapping to the existing fields (backward compatible)

| Attribution | `Episode.origin` |
|---|---|
| `observer_confirmed`, `observer_likely` | `observer` |
| `network` with a `single_path` or `unknown` layer verdict, no AP disconnect, no router log line and no host samples in the session | `unknown` |
| every other result, also `inconclusive` | `network` |

Incidents are the overlapping episodes (`stages/incidents.rs`). Each incident counts once, by the
first rule that holds:

1. network incident: one of its episodes is network-caused (`Episode::is_network_caused`:
   `network`, `network_despite_host` or `host_and_network`, origin not `observer`, not
   load-provoked);
2. observer incident: every episode has origin `observer`;
3. inconclusive incident (`Report.inconclusive_incidents`): an episode is `inconclusive`;
4. load incident: the rest.

An episode is load-provoked when it has own speed test ticks, its origin is not `observer` and it
lasts at most 45 s<!--lim: LOAD_EPISODE_MAX_S--> (`analyze::limits::LOAD_EPISODE_MAX_S`).

The headline layer counts network incidents the same way: one vote per network incident, by the
episode that names it (`verdict::tally`, task 0496). Known limits (docs/ANALYSIS-MAP.md D16, D17):
a router outage of up to half of a longer Wi-Fi outage shows only in the episode list, and the
support pack joins the episodes of sessions that overlap in time into one vote.

Wi-Fi and a wired path that fail beside a healthy third path (for example LTE) give the layer verdict `mixed`, also for `wan_down` with `isp_down` (ADR 0023).

### Explanations

Every result carries translatable messages (`Msg`):
- `evidence`: one line per suspect and per counter-evidence (`a_scan`, `a_overrun`,
  `a_driver_reset_after`, `a_other_path`, `a_router_log`, ...), with the seconds it explains;
- `flip`: what would change the result (for example "if the Ethernet path had failed at the
  same time, this would be a network fault"), so a reader can check it.

## 7. Scenarios (tests)

<!--lim-off: scenario inputs and results, tied to unit tests; a limit restated here has its own marker-->
`t` = tick (1 s). "Wi-Fi out 4 s" = 4 bad ticks. Ethernet "ok" = comparable path that stayed
fine. Each row is a unit test on `attribute()` (`a01_…` to `a34_…` in `attribution_tests.rs`).
Rows marked **E2E** are also tested through `Analyzer` with samples and events: `a10_e2e_…`,
`a21_e2e_…`, `a22_e2e_…`, `a28_e2e_…`, `a31_e2e_…` there; A14, A15 and A20 in
`tests/host_and_router.rs` (`own_activity_and_the_scan_tail_make_observer_incidents`,
`dual_path_drop_during_own_speed_test_is_load_incident`,
`throttling_driver_reset_and_corroborated_outage_attribution`; these three check the incident
counts and origin, not the grade). A15b: `a_speed_test_on_one_path_is_own_load_on_every_path_behind_the_same_gateway`
there.

| # | Situation | Expected | Why |
|---|---|---|---|
| A1 | Wi-Fi out 4 s, scan on 3 of 4 ticks, Ethernet ok | `observer_confirmed` | scan explains 5 s ≥ 4 s; scan cannot be contradicted by a healthy cable |
| A2 | Wi-Fi out 40 s, scan on 3 ticks, Ethernet ok | `host_and_network`, host 5 s, network 35 s | scan explains 5 s (r = 0.125) |
| A3 | Ethernet out 10 s, Wi-Fi scan at the same time, Wi-Fi ok | `network` | a Wi-Fi scan cannot break the cable (scope) |
| A4 | Both paths out 20 s, `SuspendGap` inside | `observer_confirmed` on both | all-path suspect; the other path failing is not counter-evidence |
| A5 | Wi-Fi out 20 s, throttling near, router log line | `network_despite_host`, confidence high | weak suspect + router log |
| A6 | Wi-Fi out 30 s, 2 of 30 ticks late, Ethernet ok | `network_despite_host` | late ticks explain 2 s (r < 0.1)<!--lim: MIXED_RATIO--> |
| A7 | Wi-Fi out 30 s, 25 of 30 ticks late | `observer_confirmed` | strong overrun, r ≥ 0.8<!--lim: OBSERVER_RATIO--> |
| A8 | Wi-Fi out 10 s with own heavy traffic on Wi-Fi, Ethernet ok | `observer_confirmed` | own load on that path only |
| A9 | Wi-Fi out 10 s with own traffic on Wi-Fi, Ethernet (no own traffic) also out | `host_and_network`, high | the clean path failed too |
| A10 | Wi-Fi out 40 s, driver reset at +20 s | `network`; note "driver reset came after the outage began" (**E2E**) | timing: consequence, not cause |
| A11 | Wi-Fi out 40 s, driver reset at −2 s, Ethernet ok | `observer_confirmed` | reset first, iface-scoped |
| A12 | Wi-Fi out 15 s, power-save on, Ethernet ok | `network_despite_host`, medium | power-save cannot cause 15 s of full loss |
| A13 | Wi-Fi out 2 s, power-save on, Ethernet ok | `observer_likely` | 1–2 missed beacons; weak |
| A14 | Wi-Fi out 8 s, own speed test on 7 ticks, Ethernet ok | `observer_confirmed` (**E2E**) | short, uncorroborated |
| A15 | Both out 6 s during own speed test | `host_and_network` → load incident, origin `network` (**E2E**) | the WAN gives up under load |
| A15b | Speed test on one path, both paths share the WAN, out 6 s | load incident on both; only the other path out: own load (as A14); the other path on its own WAN (public address, else gateway MAC, else gateway address differs): `network` | the test loads the shared WAN (task 0541; key order task 0544; task 0354 yields to A15) |
| A16 | Wi-Fi out 30 s, nothing on the host, single path | `network`, confidence low | nothing contradicts, nothing confirms |
| A17 | Wi-Fi out 12 s, scan on 3 ticks, AP sent deauth | `host_and_network`, high, host 5 s | the AP acted; a long off-channel scan can still have provoked it |
| A18 | Wi-Fi out 20 s, low memory near, Ethernet ok | `host_and_network`, host 15 s, network 5 s | weak suspects explain at most 15 s<!--lim: LOW_MEMORY_MAX_S--> and never confirm |
| A19 | Wi-Fi out 4 s, throttling near, Ethernet ok | `observer_likely` | a weak suspect covers it all, nothing contradicts |
| A20 | Both paths out 6 s (gateway answers, internet does not), throttling near | `network_despite_host`, high (**E2E**) | a weak hint does not outweigh two failing paths |
| A21 | Both paths `lan_down` 90 s, WAN uptime reset inside | `network`, high, cause `router_reboot` (**E2E**) | both paths failed; the text names a WAN reconnect (task 0541) |
| A21b | Wi-Fi out 30 s (`lan_down` or `wan_down`), WAN uptime reset inside, Ethernet ok | `network`, medium, text "WAN reconnected" (`a_wan_uptime_reset_is_not_a_router_reboot`) | a WAN reset alone is not a router reboot |
| A22 | Wi-Fi out 6 s, `ChannelChange` 5180 → 5500 at +1 s, Ethernet ok | `network`, high, cause `channel_switch` (**E2E**) | DFS / AP channel move |
| A23 | Wi-Fi out 3 s, `Roam` at the start, Ethernet ok | `network`, medium, cause `roam` | roaming gap; the client chose it, so it is only a hint |
| A24 | Wi-Fi out 3 s, `Roam` and own scan on 2 ticks, Ethernet ok | `observer_confirmed` | the scan explains 4 s; a roam does not contradict it |
| A25 | Wi-Fi out 20 s, signal −82 dBm, Ethernet ok | `network`, medium, cause `weak_signal` | |
| A26 | Wi-Fi out 10 s, channel 85 % busy, Ethernet ok | `network`, medium, cause `busy_channel` | |
| A27 | Wi-Fi `no_ip` 30 s, Ethernet ok | `network`, medium, cause `dhcp` | |
| A28 | Both paths out 4 s, `ClockJump` inside | `observer_confirmed` (**E2E**) | the clock step explains 5 s<!--lim: CLOCK_JUMP_MAX_S--> |
| A29 | Both paths out 60 s, `ClockJump` inside | `network_despite_host` | a clock step explains 5 s<!--lim: CLOCK_JUMP_MAX_S--> of 60 (r < 0.1)<!--lim: MIXED_RATIO--> |
| A30 | Wi-Fi out 8 s, own scan on 3 ticks, `ChannelChange` at the same time | `host_and_network`, high, host 5 s, cause `channel_switch` | the AP moved channel; the scan explains only part |
| A31 | Ethernet out 5 s, carrier lost, Wi-Fi ok | `network`, high, cause `carrier_loss` (**E2E**) | cable, port or NIC |
| A32 | Wi-Fi out 30 s, 15 of 30 ticks late, router log line | `host_and_network`, high, host 15 s | strong overrun, but the router also logged an event |
| A33 | Both paths out 10 s, own heavy traffic on both | `observer_confirmed` on both | the other path had own traffic too, so it is not independent |
| A34 | Wi-Fi out 3 s, power-save on, `ChannelChange` | `network_despite_host`, high, cause `channel_switch` | weak suspect contradicted by the AP |

Bounds of tasks 0496 and 0502. These scenarios have tests outside the table above, with the
names in brackets. The golden `synthetic-host-rules` checks the suspend and reset bounds, the
power-save window and the overlap share together.

| Situation | Expected | Test |
|---|---|---|
| Suspend, then both paths or one path out 10 s / 30 s / 31 s / 100 s / 1800 s | `observer_confirmed` 10 / 30; `host_and_network` host 30, network 1 / 70; `network_despite_host` network 1800 | `the_suspend_dose_is_bounded_by_the_recovery_after_resume` |
| Suspend, then both paths `wan_down` 1800 s after resume | one network incident; the headline names a failure | `a_suspend_explains_only_the_recovery_after_resume` |
| 5 s suspend inside an 1800 s outage | both parts network-caused | `a_short_suspend_inside_a_long_outage_hides_neither_part` |
| Driver reset at the start, Wi-Fi out 60 s / 61 s / 1800 s | `observer_confirmed`; `host_and_network` host 60, network 1; `network_despite_host` network 1800 | `the_driver_reset_dose_is_bounded_by_the_recovery_after_it` |
| Driver reset, another path out too, 40 s | `host_and_network`, host 39, network 1 (contradicted) | same |
| Driver reset at resume, then the ISP is down 1800 s | network incident | `a_driver_reset_at_resume_does_not_hide_a_long_isp_outage` |
| Power-save on only in the first 10 min, 4 Wi-Fi drops later in the hour, cable fine | 4 `wifi_problem` network incidents, headline `wifi` | `power_save_explains_a_drop_only_when_it_was_on_at_that_drop` |
| Wi-Fi `lan_down` 600 s, Ethernet `lan_down` 4 s inside it | Wi-Fi cause `wifi_problem`, not `router_problem` | `the_other_path_fails_too_only_when_it_covers_a_share_of_the_episode` |
| 3 Wi-Fi incidents, 2 router incidents of 2 episodes each | headline `wifi` | `the_headline_layer_counts_incidents_not_episodes` |
<!--lim-on-->

Clock trust (an unsynchronized clock when two observers are compared) belongs to `compare`,
not to the per-incident result: `compare` already refuses to match events when clocks are not
trusted.

## 8. Not in scope

- New measurements or sensors.
- Probabilities or machine learning: the rules stay deterministic and every number is shown.
- Changing the per-tick classifier (`classify.rs`) or the live verdict.

## 9. The 30 most common real causes and coverage

How often home users meet each cause is an estimate from support practice, not a measured
statistic. "Covered" = the detective names it today; "partial" = visible in the report but not
as a named cause; "no" = not detected. Checked against the code on 2026-12-23. A cause needs an
episode: a cable without link or address has none, so its causes are named only in a tick with link.
"FS" = a row of [FAILURE-SCENARIOS](FAILURE-SCENARIOS.md) with the wrong answer of today.

| # | Cause | Side | Covered |
|---|---|---|---|
| 1 | Weak signal (distance, walls, floors) | Wi-Fi | yes (`weak_signal`) |
| 2 | Busy / overlapping channel (neighbours, co-channel) | Wi-Fi | yes (`busy_channel`); with one path the incident is `inconclusive` and the headline does not name the channel (task 0655) |
| 3 | Roaming gap between APs or mesh nodes | Wi-Fi | yes (`roam`) |
| 4 | AP deauth: band steering, load balancing, inactivity | Wi-Fi | yes (`ap_disconnect`); an association timeout counts as an act of the AP too (task 0656) |
| 5 | DFS radar channel switch on 5 GHz | Wi-Fi | yes (`channel_switch`) |
| 6 | Router reboot / firmware crash | router | partial (layer `router_problem` with two paths; `router_reboot` names a WAN reconnect, not a reboot, section 5a. A start of the monitor in the outage: FS A19) |
| 7 | Router WAN / modem sync loss (DOCSIS T3/T4, DSL resync) | line | yes (`router_wan_down`, `router_log`) |
| 8 | ISP outage or maintenance | ISP | partial (cause `line_problem` / `internet_problem`; `upstream_problem` when the answers of the ISP hop do not show which of the two failed) |
| 9 | DHCP lease failure | router | Wi-Fi: yes (`dhcp`); cable: no, the time is "not measured" (FS A23) |
| 10 | Bufferbloat under load | line | yes (load incidents, loaded RTT) |
| 11 | Evening congestion | ISP | partial (peak/off-peak RTT, evening speed on a cable, hourly profile) |
| 12 | ISP DNS outage | ISP | yes (`dns_provider`; `dns_router` for the router's relay, `dns_all` for blocked port 53; sessions before task 0224: cause `dns` only). Not: a failure on one path only (FS A27), a partial failure (FS A28) |
| 13 | Problems beyond the ISP (peering, a target down) | internet | partial (cause `internet_problem`; one dead target reads as loss of the line, FS C9) |
| 14 | Bad patch cable / port / NIC | local | partial (`carrier_loss` only when the path also has a bad tick with link; else a flapping cable is "not measured" and the headline can say "healthy", FS A22, A24. `check` CRC/duplex) |
| 15 | Router overheating or CPU overload | router | no (needs router CPU/temperature telemetry) |
| 16 | Router NAT / conntrack table full | router | no |
| 17 | PPPoE session reconnect | line | yes with `[router]` (`router_reboot`: the WAN uptime went back; `router_wan_down`); no without it |
| 18 | Mesh backhaul drop | Wi-Fi | partial (all clients of a node fail: visible with a second observer) |
| 19 | Powerline / MoCA adapter drop | local | partial (`wired_problem` beside a good Wi-Fi; `carrier_loss` does not fire: the link stays up) |
| 20 | Rogue DHCP / IP conflict | LAN | partial (security events) |
| 21 | Client power-save | host | yes (`power_save`), only for a drop of at most 2 ticks<!--lim: POWER_SAVE_MAX_TICKS--> |
| 22 | Own off-channel scan | host | yes (`scan`) |
| 23 | Own downloads, updates, backups | host | yes (`self_traffic`) |
| 24 | Own speed test | host | yes (`speed_test`, load incidents) |
| 25 | Host sleep / suspend | host | yes (`suspend`) |
| 26 | Driver / firmware reset, USB autosuspend | host | yes (`driver_reset`; `check` USB power); a reset that the driver reports more than 5 s<!--lim: DRIVER_RESET_MAX_OFFSET_S--> late reads as a consequence (task 0659) |
| 27 | Host CPU / disk stalls | host | yes (`overrun`; `check --deep` PSI) |
| 28 | Throttling / undervoltage / low memory | host | yes (`throttling`, `low_memory`) |
| 29 | Clock step | host | yes (`clock_jump`) |
| 30 | VPN carrying the probes | host | partial (`check` warns; not per incident) |

How many scenarios are enough: every suspect needs at least one case for each way it can go —
it covers the outage, it covers a part, it is out of scope, it comes too late, and it is
contradicted — and every named network cause needs one case. That is about 40 cases; A1–A34
plus the existing end-to-end tests cover the matrix except "too late" for suspects other than
the driver reset (they have no start time yet).

## 10. Masking: when a condition blocks a conclusion (implemented: M1, M2, M3, M5, M11 per incident; M8 in the classifier; M9a per episode; M4, M6, M9, M10, M13, M16, M17 per session; M15 in `compare`; M7 not implemented)

Status: rows marked **Implemented** are tested. Per incident: M1, M2, M3, M5, M11 in
`attribution/blinding.rs` (tests `m01_…` to `m11_…` in `attribution_tests.rs`). Per episode: M9a in
stage `context`. Per session: M4, M6, M9, M10, M13, M16, M17 in `stages/masking.rs` (tests in
`tests/trust_masking_episodes.rs`, M17 in `tests/gateway_silent.rs`). M8 is a rule of `classify`. M15 is in `compare/trust.rs` (tests `m15_…` in `compare_tests.rs`). M12 and M14
are design only; the analysis does not read the data of M7.

M15 (compare; the advice side is not built): the level is `Report.observer_trust` of each session;
`caution` is tolerated. An incident that only `polluted` observers saw is `not_confirmed`: no finding
counts it, also when two polluted observers share it, and it corrects no cause. A `polluted` point,
failed or up, takes no part in an incident that a clean point saw (task 0412): the incident does not
list it as affected or unaffected, its episodes do not join the clean ones, and the kind, the detail
and the tallies are the ones without it. So it confirms no shared, line or Wi-Fi-only fault, denies
none, corrects no cause and makes no incident "local". When one clean point failed and no other clean
point measured, that failure makes no incident; only the parts of a polluted outage outside the clean
failure stay `not_confirmed`. An edge shorter than 10 s<!--lim: SHORT_PART_S--> that a clean failure
leaves of a polluted outage is no row; a short polluted outage stays a row when at least the clock
tolerance (2 s<!--lim: inline-->) is between it and the clean failure (task 0599). The cable of a
polluted observer makes no outage "Wi-Fi only" (in the comparison and in the support pack). A polluted point is
never ranked best or worst, and its row says "not ranked" (compare view, Markdown, support pack).
Its numbers stay as measured, so no real outage is hidden. With no clean observer the report also has
a blind (`network`, `observer_polluted`), no ranking and no network fault.

A point that did not stay up (tasks 0613, 0622, `compare/stayed_up.rs`): a path is proof of a working
network only for the time in which it was measured and did not fail. An outage of that path with an
`inconclusive`, an observer or a load cause is no network fault, but it does not show the network up
either. The analyzer gives the times of each path without a measurement (`IfaceReport::not_measured`): no
link, no probe result, or no sample. A time counts when it is longer than half a tick
(`NOT_MEASURED_MIN_TICKS`). So a point without a network-caused episode in an incident is judged by its
proven share of the incident: the time inside the session and outside its outages, its gaps and the
times without a measurement. A clock difference moves such a time and does not make it longer: it takes
at most its own length, and at most what it covers of the incident when it moves by the clock tolerance.
Estimates in `lw-core/src/limits.rs` divide the share:

- At least `STAYED_UP_MIN_SHARE` for all measured paths together, and no gap at that time: the point stayed
  up. It is `unaffected`, and only such a point makes a failure `local_only` or `band_specific`. When a
  third clean point was up only for a part, or proved nothing, the detail of the row says so.
- Less, but one measured path of the point has more than `PARTLY_UP_MIN_SHARE` by itself: the point is not
  listed, but it counts as active. The path was also really up, without the tolerance, for more than
  `PARTLY_UP_MIN_TOLERANCES` clock tolerances or for `PARTLY_UP_MIN_SHARE_OF_SHORT` of the incident,
  because the time of two failed points contains the difference of their clocks. The router and the line
  worked for that path, so the outage of two or more other points is `partial_overlap`, not
  `shared_outage`. `wifi_only_outage` stays, because its proof is the own cable of a failed point; a Wi-Fi
  path that was up for such a part denies it.
- Else the point takes no part, as a `polluted` one.

Each kind of proof needs a tick of the point in the time that was up. The report has the distance of the
ticks (`tick_s`), not their times, so the proven time must be at least one tick long. A point with slow
ticks proves nothing about an outage that is shorter than its tick.

When only one point failed and no other point stayed up, there is no incident.

The correction of a one-path cause (`compare/one_path.rs`) reads no incident. One path of another clean
point on the same network is enough, when it is itself proven up for `STAYED_UP_MIN_SHARE` of the episode:
the router and everything beyond it worked for that path, also when the other path of its point failed.
A path with its own network-caused outage in the same incident (within the clock tolerance) corrects
nothing, however short that outage was: the comparison counts this path as failed.
"The cable stayed up" in the support pack (`pack_rules/wifi_only.rs`) is the same rule for a cable path.

Limits: with one path that failed or had no link the point did not stay up, also when its other path was up;
it then only counts as active. A path that was never measured does not count. A gap here is a hole of more
than 5 ticks<!--lim: inline--> and more than 15 s<!--lim: inline-->, a restart of more than
5 s<!--lim: START_GAP_MIN_S--> or a host suspend; a gap that touches the incident takes the full proof, a
shorter hole takes only its own time. A path with more than 4096<!--lim: NOT_MEASURED_MAX_SPANS--> times
without a measurement loses the proof of some short measured times between them (ROADMAP §9).

Phase 2: `Report.session_blinds: Vec<SessionBlind>` with `SessionBlind { element, by, share_pct, msg }`
(rule 3: reported once, in the Markdown section "Session-wide limits" and as a list under the KPI
tiles in the web report). `Element` also has `latency`, `isp`, `timing`, `network`; `BlindCause` also
has `power_save`, `vpn`, `monitor_gap`, `observer_polluted`, `self_traffic`, `own_speed_tests`,
`isp_hop_unknown`, `gateway_silent`.
Thresholds (rule 2: below them nothing is blinded):

| Row | Threshold |
|---|---|
| M4 | power-save on in at least 5 %<!--lim: POWER_SAVE_BLIND_PCT--> of the power-save readings (host samples and Wi-Fi records) |
| M9 | any monitor gap above 5 s<!--lim: START_GAP_MIN_S--> or host suspend; `share_pct` = gap share of the session |
| M10 | Observer Trust `polluted`; every non-observer finding gets confidence at most `medium` (`masking::cap_polluted`, after attribution and trust) |
| M13 | own heavy traffic in at least 10 %<!--lim: EVENING_SELF_TRAFFIC_BLIND_PCT--> of the evening ticks (18-24 local)<!--lim: EVENING_HOURS.start, EVENING_HOURS.end--> of the worst interface |
| M6 | at least 2<!--lim: EVENING_SPEEDTESTS_MIN--> own speed tests in the evening and evening time / tests below 2 h<!--lim: EVENING_SPEEDTEST_EVERY_S-->; `share_pct` is 0 (no share applies) |
| M16 | a network-caused episode failed beyond the router (its layer verdict `is_beyond_router`, or the verdict is `single_path` and `wan_down` is its state or onset; task 0250) and the ISP hop was not known for it (`EpFlags::isp_known`, per run and per hop change, as the layer verdict reads it; task 0208); element `line`, `share_pct` 100. The "0 line/ISP" count says nothing then. The text counts these outages (`n`, task 0209); one outage is one incident group, so `n` is never more than the incidents (task 0250) |
| M17 | the gateway of a path answered no probe of the session (at least 5 probes<!--lim: GATEWAY_SILENT_MIN_PROBES-->), or it answered in less than 50 %<!--lim: GATEWAY_REPLY_MIN_SHARE--> of at least 30 ticks<!--lim: GATEWAY_REPLY_MIN_TICKS--> that can tell (a gateway reply, or an internet reply without one; `GatewayReplies::silent`); a tick without a gateway probe does not count; element `router`, one line for each such path. A limit line only: no verdict, attribution or incident count changes (task 0525). An outage of such a path names no layer beyond the router without another proof (M19, FS A20) |

M7 (VPN) is **not implemented** in the analysis. The collector records the signal (task 0219): host samples
carry `tunnel_up` and `vpn_default_route`, and events `vpn_up` / `vpn_down` mark a change. No analysis reads them. Existing patterns and
findings are not removed by a session blind; the blind states what they cannot prove.
Note: Observer Trust is `polluted` when power-save reaches the M4 share (5 %)<!--lim: POWER_SAVE_BLIND_PCT-->, so M10 then applies too.
Below that share it is `caution`.

Implemented in phase 1: `Finding.blinded: Vec<Blind>` with `Blind { element, by, msg }`;
`Element` = `router | line`; `BlindCause` = `busy_channel | weak_signal | clock_unsynced`;
`Attribution::Inconclusive`; the fact `IncidentFacts.clock_unsynced`. `Inconclusive` replaces
`network` / `network_despite_host` / `host_and_network` only for a Wi-Fi incident with a blinding condition at or
above its threshold (`BUSY_CHANNEL_PCT` or a busy time of section 5a, `WEAK_SIGNAL_DBM`) and nothing independent: no
comparable path, no other failed path (a second Wi-Fi path on busy air too does not count, when the router did not answer it), no trusted router log, router reboot or WAN-down, no AP
disconnect (one that is only a timeout does not count on a busy channel) or channel switch. An episode that proves it failed beyond the router
(`beyond_router_proven`, ADR 0010) is not blinded by the radio. Confidence is `low`. The engine counts it apart
(`Report.inconclusive_incidents`), never as a network incident. Observer results never carry blinds.

Section 6 asks "who caused this incident". A second question is "what can this incident
prove at all". Some conditions do not cause the outage but **blind** the measurement for one
element: a 90 %<!--lim: none--> busy Wi-Fi channel does not prove the router failed, but it also means a
Wi-Fi-only drop says nothing about the router. Other conditions are small and must be
**tolerated**: they lower confidence a little but do not block anything.

A condition that blinds names the elements that it hides (`Element`) and its cause
(`BlindCause`). Per incident the detective reports:

- `blinded`: elements it cannot judge, each with the condition that blinds it;
- `inconclusive` as an extra attribution when the condition blinds the element that the
  verdict would blame **and** no independent path or log can see past it.

Rules:
1. An **independent path unblinds**: a healthy Ethernet path proves the router and line were
   fine even while the Wi-Fi channel was saturated (the incident stays a Wi-Fi incident).
2. A **small condition never blinds**: it is below its threshold (see above).
3. A **session-wide condition** (power-save on all night, Observer Trust `polluted`) blinds the
   element for the whole session and is reported once, at the top, not on every incident.
4. **Nothing is invented**: when an element is blinded, the report says so; it never falls back
   to a guess.

<!--lim-off: scenario inputs; a limit restated here has its own marker-->
| # | Situation | Expected | Why |
|---|---|---|---|
| M1 | Wi-Fi-only drop 20 s, channel 90 % busy, no Ethernet | `inconclusive` for `router`, `line` | the busy channel hides everything behind the AP **Implemented.** |
| M1b | As M1, but the channel is 22 % busy for half an hour and 0.1 % is usual, with little own traffic | `inconclusive` for `router`, `line`; both numbers in the cause | against its usual level the channel is as good a reason (ADR 0025) **Implemented.** |
| M2 | The same, but Ethernet stays fine | `network`, Wi-Fi incident; router and line judged healthy | the cable path unblinds **Implemented.** |
| M3 | Wi-Fi-only drop, signal −86 dBm, no Ethernet | `inconclusive` for `router`, `line` | as M1 **Implemented.** |
| M4 | Power-save on all session | `blinded: latency` for the session (stall counts, bufferbloat, RTT medians); outages still judged | power-save adds latency, not long loss **Implemented** (session level). |
| M5 | Clock not synchronized, router log imported | `router_log` matches not used as counter-evidence; note | ±120 s<!--lim: ROUTER_LOG_WINDOW_S--> matching needs a trusted clock **Implemented** (also: the router log does not raise confidence; note `blinded: line` by `clock_unsynced`). |
| M6 | Own speed test every 30 min in the evening | `blinded: isp` for the evening congestion pattern | own load is confounded with ISP peak load **Implemented** (session level). |
| M7 | VPN active during the session | `blinded: isp`, `line` for internet-path incidents | probes travel the tunnel **Not implemented:** the analysis does not read the VPN signal. |
| M8 | Router ignores ICMP (rate limit), internet fine | gateway loss does not blame the router | the router is busy answering, not down. **Implemented** (classifier): a tick with an internet answer is never `lan_down`, whatever the router does; a router that never answered in the run gives no `lan_down`; with no router answer in the loss window its lost pings are no loss. Limit: a router that answers some pings keeps its lost pings in the `degraded` loss share. Second limit: after one answer in the run, its silence in an internet outage is `lan_down`, so a line fault reads as `router_problem` (FS A21). |
| M9 | Monitor gap (service restart, disk full) | no conclusion inside the gap; gap listed | nothing was measured **Implemented** (session level, element `timing`). |
| M9a | An episode starts at the first tick of its path after a named monitor gap (a restart with `gap_s` above `START_GAP_MIN_S`, or a host suspend) | attribution and cause stay; `blinded: timing` by `monitor_gap`; confidence at most `medium`; not joined with the episode before the gap; an observer finding stays | its real start and its first state (`onset_state`, read by the layer verdict) are not known **Implemented** (per episode, ADR 0011; stage `context`, `mark_cut_at_start`). |
| M10 | Observer Trust `polluted` all night (late ticks) | every network result at most `medium`; no `observer_confirmed` needed per incident | session-wide; reported once **Implemented** (cap applied in the engine; one session blind). |
| M11 | 2 % of ticks late (Trust `caution`) | nothing blinded; one note | tolerated (rule 2) **Implemented** (conditions below their threshold, such as 2 of 30 late ticks, blind nothing). |
| M12 | Mesh / repeater between the observer and the main router | `router` means "the nearest Wi-Fi node"; note | the observer cannot see past the node |
| M13 | Host downloads heavily all evening | `blinded: isp` for evening RTT / speed patterns | own load **Implemented** (session level). |
| M14 | Repeated DFS channel switches all night | Wi-Fi incidents judged; cause `channel_switch`; advice: use a non-DFS channel | not blinding, a cause |
| M15 | Two observers, one `polluted` | `compare` uses the clean one for shared incidents | the polluted one cannot confirm or deny **Implemented** (compare). |
| M16 | An outage beyond the router while the ISP hop is not known | `blinded: line` for the session; the incident counts as beyond the router | without the hop, line and internet are not separated **Implemented** (session level). |
| M17 | The router of a path drops our ICMP all session, internet fine | `blinded: router` for the session, one line per path; a report without an outage says "the router layer is not measured", not "clean" | a silent router is no fault, and nothing was learned about it **Implemented** (session level, task 0525). |
| M19 | (M18 is in [platform-signals](design/platform-signals.md).) Two paths fail, and the router answered in less than 95 %<!--lim: GATEWAY_EVIDENCE_SHARE--> of the bad ticks, on each path alone, and in the ticks of the longest outage also on the paths behind one router together (FS A19, A20). Or only a path with a shorter outage has this proof, and its answers cover less than 75 %<!--lim: LONGEST_OUTAGE_COVER_SHARE--> of the longest outage | router and line not separated; confidence not `high` | two paths need the same proof as one path (ADR 0010, ADR 0027). **Implemented** (tasks 0770, 0816, 0819): `router_or_beyond`, `medium`. |
| M20 | The router or the ISP hop was silent also in the good ticks before the outage (FS A21, A25) | its silence in the outage proves nothing about its layer | a silence that is there without a fault is no evidence of a fault. **Not implemented:** one answer in the run counts for the whole run. |
| M21 | A cable had no link or no address for a large part of the session (FS A22, A23, A24) | the first sentence names this time | "not measured" is not "healthy". **Not implemented** above the limit of `little_measured`: only the coverage line. |
<!--lim-on-->
