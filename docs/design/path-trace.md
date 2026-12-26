# ICMP path trace and Path MTU: collection only (spec for task 0226a)

Status: built (0226, follow-ups 0483), collection only: no rule reads the events. Open: the path MTU probe at each level (0643), a finding from it (0645).
Sections 2 to 6 are the contract. Sections 8 and 9 are the worker brief and are history.
Approved by the coordinator under the owner's 2026-12-10 overnight mandate; owner may revert. Spec for the collection part of task
[0226](../../tasks/done/0226-n8-icmp-path-trace-on-incident-and-pmtu-black-hole.md).
Owner answer 2026-12-09: "collect only". Sources: ADR 0018 (evidence bundle, D5 redaction),
docs/design/evidence-levels.md (level `deep`), docs/CONTRACTS.md "Session format".

## 1. Frame

1. linkwatch records a per-hop ICMP trace of a path when that path fails beyond the router,
   and a Path MTU probe of the path. It stores the result as session events. The evidence
   bundle (ADR 0018) copies them, redacted.
2. **No rule reads them before 1.0.** No new `Verdict`, cause, `Attribution`, finding, advice
   or `check` item. No pure analyzer stage (`analyze/stages/trace.rs` is not made). No PMTU
   black-hole decision: the event holds the raw results per size, not a `black_hole` flag.
3. The trace is a hint, not proof: routers rate-limit time-exceeded, return paths differ, MPLS
   hides hops, a dead WAN shows only the gateway. A later rule (after 1.0) reads the events;
   this spec only makes sure that the events hold the facts that such a rule needs.
4. IPv4 only. 0228 is built and the trace did not change: no open task for an IPv6 trace was found.

## 2. When a trace runs (trigger)

1. **Level.** Only while the evidence level in force is `deep` (evidence-levels.md section 2,
   row `deep`: "trace on an incident (0226 collection)"). At `basic` and `diagnose` no trace
   and no PMTU probe runs. The run asks `EvidenceLevel::sources()` (0431); no other file names
   a level.
2. **Incident trace.** One pure function `crates/lw-run/src/tick/trace_trigger.rs::due(state,
   now) -> Option<TraceRequest>`. A trace of path P is due when all of these are true:
   1. P has `TRACE_TRIGGER_TICKS` (3) instantaneous ticks in a row in `isp_down` or `wan_down`,
      or in `degraded` with an answer from the gateway in the same tick (loss or delay is
      beyond the router).
   2. No trace of P ran in this outage of P. An outage of P ends at the first tick of P that is
      not in the states of item 1. So: **one trace per incident per path.**
   3. The last trace of P (any trigger) started at least `TRACE_MIN_GAP_S` (300 s) ago, on the
      boot clock: a step of the wall clock does not block a trace (task 0483).
   4. P has fewer than `TRACE_MAX_PER_DAY` (96) traces in this UTC day.
3. States `link_down`, `no_ip`, `lan_down` and `dns_down` never trigger: hop 1 does not answer,
   or the fault is not on the route.
4. **Baseline trace.** Once per `TRACE_BASELINE_S` (3600 s) per path while the path is `ok`,
   and once `TRACE_BASELINE_FIRST_S` (60 s) after `deep` starts. It shows the normal route, so
   a later rule can compare. Items 2.3 and 2.4 apply to it too.
5. **Where it runs.** The tick loop calls `due` and sends the request with `try_send` on a
   channel of `TRACE_QUEUE` (4) entries to `crates/lw-run/src/trace_task.rs`. A full channel
   drops the request and adds 1 to the run counter `trace_dropped`. The tick loop never waits
   for a trace. The task runs one trace at a time over all paths.

## 3. Limits of one trace

| Name | Value | Reason |
|---|---|---|
| `TRACE_MAX_HOPS` | 12 | a home route reaches a large network in at most 10 to 12 hops |
| `TRACE_PROBES_PER_HOP` | 3 | 3 answers give loss in steps of 33 %, as `traceroute` |
| `TRACE_SEND_GAP_MS` | 100 | at most 10 packets per second, below common ICMP rate limits (1 to 100 per s) |
| `TRACE_PROBE_TIMEOUT_MS` | 300 | a home route answers well under 300 ms; 4 silent hops (12 x 300 ms = 3.6 s) after up to 4 answering hops end `silent` inside 5000 ms, and one router that ignores ICMP costs 0.9 s (task 0483, decision 9) |
| `TRACE_SILENT_STOP` | 4 | after 4 hops in a row with no answer, more hops add no fact |
| `TRACE_MAX_PACKETS` | 36 | 12 x 3; a hard stop also when a bug makes more |
| `TRACE_MAX_DURATION_MS` | 5000 | 36 x 100 ms plus the last timeout (3.9 s), rounded up; it also bounds slow answers |

1. Target: the first configured internet target of the path (the target of the internet
   probe). TTL 1 to 12, one echo in flight at a time, the next one 100 ms after the last send.
2. Stop at the first of: the target answers with an echo reply or an "unreachable" from the
   target address itself (`reached`, task 0483), hop 12 is done
   (`max_hops`), 4 silent hops in a row (`silent`), a socket error (`error`), the run stops
   (`cancelled`), 5000 ms passed (`timeout`).
3. Socket: the unprivileged ICMP ping socket of `crates/lw-sense/src/probe/icmp.rs`, bound to
   the path interface (`SO_BINDTODEVICE`), `IP_TTL` per probe, time-exceeded and unreachable
   read from the error queue (`IP_RECVERR`, `MSG_ERRQUEUE`), as `discover_isp_hop` does today.
   No new capability. No subprocess.
4. Cost per path at most: 36 packets per incident, plus 36 per hour of baseline, plus 18 for
   PMTU (section 4) per link change. 96 traces per day = 3456 small packets per day.

## 4. Path MTU probe (collection only)

1. Runs at level `deep` only: once `TRACE_BASELINE_FIRST_S` after `deep` starts, and once after
   each `LinkChange` of the path with link up. Not more than once per `TRACE_MIN_GAP_S` per path.
2. Target: the gateway, then the first internet target. Total sizes, in this order: 1500,
   1492, 1480, 1460, 1400, 1280. Three echoes per size, 100 ms apart, timeout 1000 ms.
   `IP_MTU_DISCOVER = IP_PMTUDISC_PROBE` (DF set, cached PMTU ignored). At most 18 packets
   per target. Stop for a target at the first size with 3 of 3 answers.
3. Per size it records: sent, answered, a local `EMSGSIZE` (the host interface MTU is smaller),
   and the next-hop MTU of an ICMP "fragmentation needed" (type 3 code 4, `ee_info`).
4. No decision. The event does not say "black hole". A later rule decides (task 0226
   follow-up after 1.0).

## 5. Format (additive)

Two new `EventKind` variants, last in the enum (`crates/lw-model/src/model.rs`, append-only),
types in the new file `crates/lw-model/src/model/trace.rs` (one `mod`, one `pub use`).
Lines keep `v = SCHEMA_VERSION` (1). CONTRACTS.md rules: a new variant needs no version step;
an older reader reads `EventKind::Unknown`; every field after 1.0 is `Option` or
`#[serde(default)]`.

### 5.1 `path_trace`

| Field | Type | Meaning |
|---|---|---|
| `iface` | string | the path |
| `trigger` | `incident` \| `baseline` | why it ran |
| `onset` | time, optional | first bad tick of the outage (`incident` only) |
| `state` | path state, optional | instantaneous state at the trigger (`incident` only) |
| `target` | IPv4 address | the configured internet target (public, from the config) |
| `stop` | `reached`, `max_hops`, `silent`, `error`, `cancelled`, `timeout` | how it ended |
| `duration_ms` | integer | from the first send to the end |
| `hops` | list, at most 12 | one row per TTL that was sent, in TTL order |
| `error` | string, optional | the code of the socket error that ended the trace (`permission`, `send_failed`, ...), set with `stop` `error`; absent when there was none and in lines of older sessions |

Hop row:

| Field | Type | Meaning |
|---|---|---|
| `ttl` | 1 to 12 | the TTL |
| `class` | hop class (5.3) | who answered; `none` when no probe of this TTL got an answer |
| `addr` | IPv4, optional | only for class `isp_hop` and `public`; absent for every other class |
| `sent` | 1 to 3 | echoes sent |
| `answered` | 0 to 3 | answers from that TTL (time-exceeded, echo reply or unreachable) |
| `kind` | `time_exceeded`, `echo_reply`, `unreachable`, optional | the ICMP type of the answers |
| `rtt_ms` | number, optional | median RTT of the answers, 0.1 ms steps |
| `other` | bool, default false | the answers of this TTL came from more than one address (load balancing); `class` and `addr` are of the first |

### 5.2 `pmtu`

| Field | Type | Meaning |
|---|---|---|
| `iface` | string | the path |
| `trigger` | `deep_start` \| `link_change` | why it ran |
| `target_role` | `gateway` \| `internet` | which target; no address (the gateway is private; the internet target is in the config) |
| `sizes` | list, at most 6 | rows `{size, sent, answered, local_emsgsize, frag_needed_mtu?}` in the order of 4.2 |
| `error` | string, optional | the code of the socket error that ended the probe (`permission`, `send_failed`, ...); an empty `sizes` with no `error` means a cancel before the first send; absent in lines of older sessions |

### 5.3 Hop class (decided at record time)

One pure function `crates/lw-sense/src/probe/trace_class.rs::hop_class(addr, ctx) -> HopClass`,
`ctx` = path gateway, path subnet, known ISP hop of the path (`probe::discover_isp_hop`).

| Order | Class | When |
|---|---|---|
| 1 | `gateway` | equal to the path gateway |
| 2 | `lan` | inside the path subnet |
| 3 | `isp_hop` | equal to the known ISP hop of the path |
| 4 | `cgnat` | in 100.64.0.0/10 (shared address space, RFC 6598) |
| 5 | `private` | RFC 1918, link-local 169.254.0.0/16, loopback, or any other non-global address |
| 6 | `public` | every other address |
| - | `none` | no answer from this TTL |

1. The first class that applies wins. The address is **not stored** for `gateway`, `lan`,
   `cgnat` and `private` (task 0226: "a private responder is stored only as `private`").
2. `isp_hop` and `public` keep the address in the session: a later rule needs it to tell the
   provider's network from the rest. The session already holds the ISP hop address today
   (`Note` text, ADR 0018 Context fact 5).
3. New `session-fields.txt` lines only (`event.path_trace`, each field, `event.pmtu`, each
   field). A compat test pins one line of each kind.

## 6. Redaction

### 6.1 Evidence bundle (ADR 0018 D5, new rows)

| Item | In the session | In the bundle |
|---|---|---|
| `path_trace.target` | address | role `internet` |
| hop `addr`, class `isp_hop` | address | not copied; class `isp_hop` stays |
| hop `addr`, class `public` | address | `pub1`, `pub2` ... per bundle, in order of first appearance; the same address has the same alias in every trace of the bundle |
| hop `class`, `ttl`, `sent`, `answered`, `kind`, `rtt_ms`, `other` | values | copied |
| `pmtu` | no address | copied, with `error` |
| `path_trace.error`, `pmtu.error` | a fixed code word | a known code is copied; any other text becomes `other` (task 0598) |

1. The copy rule lives in `crates/lw-store/src/evidence/redact.rs`, as every kind (ADR 0018
   D5). Until 0226 adds it, the D5 default applies: `{ts, type}` only (fail closed).
2. Test (0226): a session with a `path_trace` that holds a public hop, the ISP hop and the
   target. No byte of the bundle holds any of the three addresses; the aliases and classes
   are there.

### 6.2 Other surfaces

1. **Support pack** `isp`, `landlord`: no trace and no PMTU content before 1.0 (no rule reads
   them; a raw hop table without a rule invites a wrong claim). Pack `admin`: the bundles as
   written (ADR 0018 D6), so the redacted trace is there.
2. **Web, CLI `analyze`, Markdown, headline, alerts, advisor:** no change. `verdict::headline`
   unchanged. The evidence view of 0427b (`linkwatch evidence`, the web evidence routes) shows
   the events of a bundle by its generic event row; no new view.
3. **Logs:** `tracing` lines of the trace task hold the interface, the stop reason and counts;
   never an address.

## 7. Hard cases

| Case | What happens |
|---|---|
| WAN dead | hop 1 `gateway` answers, hops 2 to 5 `none`, stop `silent`; recorded as is |
| ICMP rate limit at a middle hop | hop 3 answered 1 of 3, later hops 3 of 3; recorded as is; no claim |
| Flapping outage (bad 3 ticks, ok 1 tick, again) | each outage may trigger, but `TRACE_MIN_GAP_S` gives at most one trace per 300 s per path |
| Both paths fail at the same second | two requests, run one after the other by the one task (about 10 s for both) |
| `deep` ends during a trace | the trace ends (stop `cancelled`) and is recorded |
| Run stops during a trace | stop `cancelled` if the event can still be written; else nothing |
| Channel full | the request is dropped; `trace_dropped` counter + 1; no retry |
| Host interface MTU 1400 (VPN) | PMTU rows of 1500 to 1480 show `local_emsgsize`; no decision |
| The ISP hop is not known yet | class order 3 never matches; that hop is `public`, `cgnat` or `private` |
| Load balancing at one TTL | `other = true`; class and address of the first answer |
| Clock step during a trace | `duration_ms` from the monotonic clock; `ts` from the wall clock as every event |
| Clock step between traces | the gaps (trace, baseline, PMTU) use the boot clock; the onset and the UTC day of the day cap use the wall clock |

## 8. Files that task 0226 owns

- `crates/lw-sense/src/probe/trace.rs` (new), `crates/lw-sense/src/probe/trace_class.rs` (new),
  `crates/lw-sense/src/probe/pmtu.rs` (new), `crates/lw-sense/src/probe/icmp.rs`,
  `crates/lw-sense/src/probe/mod.rs`
- `crates/lw-run/src/trace_task.rs` (new), `crates/lw-run/src/tick/trace_trigger.rs` (new),
  `crates/lw-run/src/tick/limits.rs`, `crates/lw-run/src/tick.rs` (one call and one send),
  `crates/lw-run/src/background.rs` (spawn of the task), `crates/lw-run/src/lib.rs` (one `mod`)
- `crates/lw-model/src/model.rs` (two variants, one `mod`, one `pub use`),
  `crates/lw-model/src/model/trace.rs` (new)
- `crates/lw-store/src/evidence/redact.rs` (one copy rule; only when 0427 is on master)
- `testdata/compat/session-fields.txt` (new lines only), `CHANGELOG.md`, `tasks/done/0226-*.md`

## 9. Rejects for the 0226 worker

The reviewer returns the branch when any of these is true:

1. A new `Verdict`, cause, `Attribution`, `Msg` finding, advice item, `check` item, or an
   analyzer stage, or any `lw-core` file changes.
2. A `black_hole` field or any other decision in the `pmtu` event.
3. A trace or PMTU probe runs at `basic` or `diagnose`, or the tick loop awaits a trace.
4. More than one incident trace per outage of a path, or a test does not prove the limits of
   2.2 and section 3 (gap, day cap, 36 packets, 5000 ms).
5. A private, LAN, gateway or CGNAT address is stored in the session, a log or a bundle; or a
   public or ISP hop address reaches a bundle, a pack, a log or the web.
6. A golden `expect*.json`, `snapshot*.json` or `pack-hashes.txt` changes (the golden sessions
   have no `path_trace` line; the report does not read it).
7. A removed or renamed field, a version step, or a new config key or CLI flag.
8. A subprocess, a raw socket, or a new capability.
9. A test of the hop class table without the order cases (gateway inside a CGNAT range, ISP
   hop in a private range: order 1 and 3 win).

## 10. Decisions (coordinator, owner may revert)

1. **Level of the trace and PMTU probe.** a) Chosen: `deep` only. b) All levels (cost is small).
   Reason: the owner-approved evidence-levels table puts "trace on an incident (0226
   collection)" in `deep`; no second switch.
2. **PMTU in this task.** a) Chosen: collect the raw results per size, no decision. b) Leave
   PMTU for after 1.0. c) The black-hole rule now. Reason: the 0226 "Why" says the owner
   wants trace and PMTU recorded; the brief forbids the rule before 1.0.
3. **Storage.** a) Chosen: session events, copied into the bundle by the D5 rule. b) Bundle-only
   records. Reason: one writer path; a trace outside a bundle window (baseline) is kept; the
   bundle stays a copy of stored lines (ADR 0018 Decision).
4. **Public hop addresses.** a) Chosen: kept in the session, aliased (`pubN`) in bundles.
   b) Class only, also in the session. Reason: a later rule needs the address to find the end
   of the provider's network; the session already holds the ISP hop address; bundles follow
   ADR 0018 owner answer 3 (roles only).
5. **Baseline trace.** a) Chosen: once per hour per path at `deep`. b) No baseline. Reason: a
   later rule needs the normal route to map a loss hop to home, provider or internet.
6. **Trigger states.** a) Chosen: `isp_down`, `wan_down`, and `degraded` with the gateway
   answering, for 3 ticks. b) Every bad state. Reason: other states have no route beyond the
   router to trace.
7. **Surfaces.** a) Chosen: no new view; admin pack and evidence view only through bundles.
   b) A hop table in the `isp` pack now. Reason: no rule reads the trace before 1.0; a raw
   table invites a wrong claim to the provider.
8. **Dependencies.** a) Chosen: 0226 depends on 0431 (level); the bundle copy rule waits for
   0427, and the D5 default keeps bundles safe until then. b) 0226 waits for 0427 too.
   Reason: the event is useful in the session at once; fail closed covers the order.
9. **Echo timeout of a trace** (task 0483, review 0226 f2). a) Chosen: 300 ms per echo.
   b) 1000 ms, the internet probe timeout. Reason: with 1000 ms one silent hop used about 3.2 s
   of the 5000 ms limit, so `silent` could not occur and one router that ignores ICMP ended
   the trace; an answer later than 300 ms counts as lost for that hop.
