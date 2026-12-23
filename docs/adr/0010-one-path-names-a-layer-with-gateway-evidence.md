# 0010. One path names a layer only with the gateway evidence of its episode

* Status: accepted, amended by [ADR 0027](0027-two-paths-need-a-router-answer-to-name-a-layer-beyond-it.md): two or more failing paths need the same evidence, and an answer of the ISP hop counts as a router answer; also with one path, only a real answer of the hop gives `internet_problem`
* Date: 2026-12-06

## Context

A session with one path (Wi-Fi only is a first-class case) always got the layer verdict
`single_path`, whatever its episodes showed (audit 2026-12, F1, F2). Tasks 0283 and 0284 tried to
let one path name a layer from its state, and failed review twice: the state of a tick is no
proof for a whole episode.

* `isp_down` and `wan_down` also come from a gateway that never answers ICMP (`gw_seen` false),
  and from a run that starts inside an outage.
* The state that names an episode (`dominant_state`) takes a nearer state at 25 % of the bad
  ticks: 80 % `wan_down` and 20 % `lan_down` is a `wan_down` episode. At -78 dBm this gave a
  line verdict for ticks that did not reach the router.
* `dns_down` has the same mixed-episode gap.

Owner rule: the network is never blamed falsely.

## Decision

The episode counts its own evidence: its bad ticks, and the bad ticks in which the router
answered in the same tick (`GatewayEvidence`; `classify::router_answered`: the gateway answered
ICMP, or an internet target answered by address). One failing path with no other path names a
layer only when its state is beyond the router and the router answered in at least
`GATEWAY_EVIDENCE_SHARE` (95 %) of its bad ticks (`classify::one_path_verdict`). The share is
above 1 − `NEAR_STATE_SHARE` (75 %), so a mixed episode never passes. Else it fails closed to
`single_path`.

Rules that follow:

1. One rule for live and offline: `PathClassifier` counts the evidence of its current episode,
   the analyzer of each closed episode; both call `classify::verdict_of`. An episode ends in
   both after more than `merge_gap_s` without a bad tick (`classify_cfg::merge_gap_s`: 5 s, at
   least two ticks), not when the debounced state recovers: a pause of a few fine ticks between
   a `lan_down` stretch and a `wan_down` stretch keeps them one mixed episode. A tick of our own
   speed test or scan stays in the episode but is no evidence: our load can make the radio
   fail (review 0300 R1). A tick without link (`classify::is_no_link_tick`: a wired path
   without link or address, a Wi-Fi that had no link yet in the run) is no part of an outage
   on either side: it neither extends one nor counts (task 0318). One counter does all of this
   for both sides (`classify::OutageEvidence`). The evidence needs at least the debounce
   (`Classify::debounce_ticks`) of bad ticks that are not our own activity, and never fewer
   than `MIN_GATEWAY_EVIDENCE_TICKS` (3): one tick after our 45 s speed test is no proof, and
   with the `light` profile (debounce 1 tick) three observations still are the floor (task
   0316). The analyzer reads the debounce of the session (`Opts::debounce_ticks`).
   The state of the outage is not one rule: live reads the debounced state of now, which our
   own activity never moves; offline names the episode from all its ticks (`dominant_state`),
   our own ones too. When our own ticks changed that state (the state of the other ticks
   differs), the episode proves no layer (`GatewayEvidence::discounted_named_state`). Example: our 5 s
   scan and its 3 s tail stop at the ISP hop, then 22 answered `wan_down` ticks: live says
   `internet`, offline `single_path`, never `line`. So the state can only remove a layer
   offline. Live hides a flap shorter than the debounce, for every verdict; offline an
   episode merges such flaps across pauses up to `merge_gap_s`. That is no gap in the proof:
   both sides need the same number of answered ticks that are not our own.
2. "One path" is the paths that took part (`PathState::is_comparable`), not the configured
   interfaces: an unplugged cable is no second path. Offline, a path that failed during the
   episode took part, also when its link went away later in the episode (review 0300 R2). A cable that lost link within
   `WIRED_LINK_LOSS_WINDOW_S` still takes part, and keeps one Wi-Fi path from naming a layer.
3. The router itself is not excluded. Every surface says so: headline codes `single_line`,
   `single_internet`, `single_upstream`, `single_dns` end with "With one path, the router
   itself is not excluded." (`verdict::ROUTER_NOT_EXCLUDED`, the same text in `locale_en.ts`);
   the live alert, the advice `verdict_one_path`, the live sentence of the page and the ISP
   ask have it too. `Episode::one_path` carries the fact offline. Live, the monitor decides it
   once per tick (`classify::one_path`) and writes it with the verdict (`LiveSnapshot::verdict`,
   a `LiveVerdict`); the alert, the live headline, the advice, `/api/status`
   (`router_not_excluded`) and the page read it, so no surface counts paths on its own (task 0317).
4. A concurrent session on the same network (`Same` or `Likely`) that stayed up disproves a
   layer that one path named beyond the router: the episode gets the cause of the paths
   together (`compare::one_path::reconcile`). "Stayed up" (task 0622): one path of that session
   is itself proven up for at least `STAYED_UP_MIN_SHARE` (90 %) of the episode
   (`compare::stayed_up::path_stayed_up`); a time without a link, a probe result or a sample is
   no proof, and a path with a network-caused outage in the same incident disproves nothing.
   Only a network-caused episode changes: one that
   the host or our own speed test explains keeps its cause (review 0300 R3). A one-path `dns`
   stays: `dns_down` proves that the radio carried traffic, so a cluster of DNS failures is
   never a local or band-specific Wi-Fi incident either (R4).
   The support pack uses the same rule for a cable (tasks 0388, 0622): a Wi-Fi outage shows a
   Wi-Fi-only fault only when no cable failed at that time; a corrected `wifi_problem` outage
   needs no more, any other one also a cable that stayed up.
5. A weak or busy radio blinds nothing in an episode with that proof (task 0284): the router
   answered, so the radio carried the ticks. Without the proof the blind stays and the finding
   is inconclusive.
6. `single_path` names no layer, so it loses every headline tie.

## Consequences

* Good: a Wi-Fi only session names the line, the internet or DNS when its episode proves it,
  and never from a silent gateway, a run that starts in an outage or a mixed episode.
* Good: the live verdict, the report and the support pack use one rule.
* Bad / cost: four new headline codes and texts on every surface; sessions with one path now
  show a layer where they showed `single_path`. A router fault that drops only its WAN side
  still reads as the line with one path; the caveat says so.

## Alternatives considered

* The layer from the state alone (0283 round 1): fails on the three cases above.
* Every bad tick must show a router answer (share 1.0): one lost gateway reply in a long
  outage would hide a proven layer.
* A new verdict value for "one path, layer X": every surface would need to read it, and the
  existing layer values already have the right meaning plus a caveat.

## Addendum: the host-stall caveat travels in the same value (task 0364, 2026-12-07)

The stall mark of the live hold (`OverrunHold::host_stalled`) is a field of `LiveVerdict`
(`host_stalled`), set in the same tick as the verdict and its one-path fact
(`VerdictTrack::step`). One rule reads it, `LiveVerdict::host_stall_caveat` (the mark and a
failing verdict; `AllOk` with the mark has no caveat). The live headline (`live_host_stalled`,
only from `verdict::headline`), the advice (`verdict_host_stalled`), `/api/status`
(`host_stalled`), the `verdict_change` event (optional `host_stalled`) and the page show the stall
view from it: the title names the measuring host, and the layer is "not confirmed". It wins over
the one-path sentence. The shown verdict, its start and the alert do not change, so the alert, the
headline and the web cannot disagree.
