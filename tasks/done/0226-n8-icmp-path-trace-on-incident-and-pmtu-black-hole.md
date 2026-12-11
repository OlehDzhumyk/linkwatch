---
id: 0226
title: N8: ICMP path diagnostics: low-rate per-hop trace on an incident, Path MTU and MTU black hole
status: done
priority: p2
size: l
depends: 0235, 0431
branch: t3/w90-0226
---

## Why

Owner questionnaire 2026-12-09: collect only (as IPv6 in 0228): record the per-hop trace and PMTU in the session, no new Verdict or finding (analyzer frozen). Size l -> m. A spec (0226a) with the owner's yes comes first (session format, config).

**Spec: task 0226a, [docs/design/path-trace.md](../../docs/design/path-trace.md)** (approved by the coordinator under the owner's
2026-12-10 overnight mandate; owner may revert). Where this file and the spec differ, the spec wins.
Before 1.0 only the collection: no trace stage, no `f_mtu_black_hole`, no `check` item, no
surface change (spec sections 1, 6.2, 9). The "How" and "Scenarios" below that name a rule or a
finding are the plan after 1.0 (Follow-ups).

Plan: [docs/DIAGNOSTICS-METHODS.md](../../docs/DIAGNOSTICS-METHODS.md), layer "ISP and internet".
Ids: FS = FAILURE-SCENARIOS, IA = INCIDENT-ATTRIBUTION §7 and §10, H = HOST-ISOLATION-SCENARIOS.
Today the TTL walk runs only to find the ISP hop (TTL 2-4, `probe::discover_isp_hop`). When the
ISP hop is not seen, a beyond-the-router outage is `upstream_problem` (ADR 0009); loss beyond the
provider (peering) is `internet_problem` without a location (IA §9 rows 8 and 13 are partial).
`check` warns when an interface MTU is below 1500, but no probe tests large packets (H21: "DF
probe: future"). Both methods use the same socket machinery (`IP_RECVERR`, `MSG_ERRQUEUE` in
`crates/lw-sense/src/probe/icmp.rs`), so they are one task. Split it into two commits.

1. **Feasibility.** Partly possible, no router access. Limits: routers rate-limit or drop ICMP
   time-exceeded, so loss at a middle hop that does not continue to the end is not loss; return
   paths differ; MPLS hides hops; when the WAN is dead the trace shows only the gateway. The trace
   locates loss; it is a hint, not proof. A PMTU black hole is seen only on the probed targets.
2. **How.**
   - Trace: new `crates/lw-sense/src/probe/trace.rs`. TTL 1..=`TRACE_MAX_HOPS` (12), 3 echoes per
     hop, one echo in flight per 100 ms: at most 36 packets in about 4 s. Per hop: responder (a
     private responder is stored only as `private`), loss, RTT.
   - Trigger in `lw-run`: a path is bad beyond the router (`wan_down`, `isp_down`, `net_down`, or
     `degraded` at the internet with the gateway fine) for at least 3 ticks: one trace for that
     path; then at most one per `TRACE_MIN_GAP_S` (300 s) per path. One baseline trace per hour
     while healthy, to know the normal route. Record `Event::PathTrace { iface, trigger, hops }`
     (at most 12 hops).
   - Trace rule (new pure stage `crates/lw-core/src/analyze/stages/trace.rs`): the first persistent
     loss hop k = the lowest TTL where hop k, every later hop and the target all lose at least
     50 %. Map k to a segment with the baseline route: at or before the gateway = home; up to the
     last hop in the provider's network (the ISP hop or the hops before the first hop outside its
     baseline prefix) = provider; later = internet. The stage refines only the verdict between
     `UpstreamProblem`, `LineProblem` and `InternetProblem`, and only when at least 2 hops beyond
     the router answered during the outage.
   - PMTU: new `crates/lw-sense/src/probe/pmtu.rs`. ICMP echo with
     `IP_MTU_DISCOVER = IP_PMTUDISC_PROBE` (DF set, cached PMTU ignored), total sizes 1500, 1492
     (PPPoE), 1480, 1460, 1400, 1280; read `EMSGSIZE` and ICMP type 3 code 4 (`ee_info` = next-hop
     MTU) from the error queue. Black hole = a size lost 3 of 3 while the next smaller size answers
     3 of 3 and no "fragmentation needed" came back. Runs in `check --deep` (gateway and each
     internet target) and in the monitor once after start and after each `LinkChange` (at most 18
     packets). Record `Event::Pmtu { iface, target_kind, mtu, black_hole }`. Finding
     `f_mtu_black_hole` (element `line` or `isp`); `check` item `path mtu`.
   - Capability: none (unprivileged ping sockets). Cost: at most 36 small packets per incident per
     path, rate limited; at most 18 packets per link change.
3. **Scenarios.**
   1. Peering problem (IA §9 row 13). Setup: a transit link of the provider is congested.
      Monitor: internet targets lose 60 % for 10 minutes; gateway and ISP hop fine; trace: hops 1-4
      answer, hop 5 to the target lose. Result: `internet_problem`, cause text "loss starts after
      the provider's network (hop 5)". Surfaces: headline cause, Markdown, support pack ISP ask
      with the hop table (EN and UK; private hops hidden), web incident detail.
   2. Unseen ISP hop (ADR 0009). Setup: the ISP hop ignores echo; both paths fail beyond the router.
      Trace during the outage: hop 2 answers time-exceeded, hop 3 and later lose. Result:
      `line_problem` (the access line reaches the provider's first router, the loss is right after
      it) instead of `upstream_problem`. Session blind M16 does not fire for this incident.
   3. Negative: ICMP rate limiting (FS A7, C2). Trace: hop 3 loses 66 %, hops 4 to the target
      answer 100 %. Result: no loss location; nothing changes.
   4. Negative: dead WAN. Trace: only hop 1 answers. Result: no refinement; the existing verdict.
   5. PMTU black hole (H21). Setup: a PPPoE line, MTU 1492; the router sends no "fragmentation
      needed". Monitor: 1500-byte DF echoes lost, 1492 pass. Result: finding `f_mtu_black_hole`,
      `check` item Fail, advice "set MTU 1492 on the router WAN or turn on MSS clamping". Incident
      counts do not change.
   6. Negative (observer): the host interface MTU is 1400 (a VPN, H7). The probe gets a local
      `EMSGSIZE` at once. Result: the existing `mtu <if>` check item; no network finding.
4. **Test plan.** Pure tables: hop lists to loss location (scenarios 1-4); PMTU decision table
   (scenarios 5-6); error-queue parser with synthetic `sock_extended_err` bytes; an analyzer test
   with a synthetic `PathTrace` event and samples for scenario 2. Fails on master: scenario 2 gives
   `upstream_problem`.
5. **Core** (locates line against internet faults; closes H21). Order: eighth. 0228 (IPv6) waits
   for it because both change `probe/`.

## Done when

- [x] Trace and PMTU probes at level `deep` only, with the limits of spec section 3 and 4; tests prove the per-path gap, the day cap, 36 packets and 5000 ms.
- [x] `path_trace` and `pmtu` events (spec section 5); old sessions load unchanged; `session-fields.txt` new lines only.
- [x] Hop class table with the order cases (spec 5.3); no private, LAN, gateway or CGNAT address stored.
- [x] Bundle copy rule (spec 6.1) when 0427 is on master, with the planted-address test; else a Follow-up line.
- [x] No golden file changes; no `lw-core` change; CHANGELOG `Unreleased`.

## Follow-ups

- After 1.0: trace stage (loss location), `f_mtu_black_hole`, `check --deep` item `path mtu`, surfaces; see "How" and "Scenarios" above.

## How to check

`TARGET_VOLUME=lw-target-0226 scripts/ci.sh --docker`.
Files you own: `crates/lw-sense/src/probe/{trace,trace_class,pmtu,icmp,mod}.rs`, `crates/lw-run/src/trace_task.rs`, `crates/lw-run/src/tick/{trace_trigger,limits}.rs`, `crates/lw-run/src/tick.rs`, `crates/lw-run/src/background.rs`, `crates/lw-run/src/lib.rs`, `crates/lw-model/src/model.rs`, `crates/lw-model/src/model/trace.rs`, `crates/lw-store/src/evidence/redact.rs` (only when 0427 is on master), `testdata/compat/session-fields.txt`, `CHANGELOG.md`, `tasks/done/0226-*.md`.
