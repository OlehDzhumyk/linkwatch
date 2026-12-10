# 0012. IPv6 results are additive fields of the same sample, judged as separate evidence

* Status: accepted
* Date: 2026-12-08

## Context

Owner decision O2 (2026-12-06, docs/RELEASE-1.0.md) puts IPv6 probing into 1.0: task 0228,
after 0235 (`IpAddr` types), 0224 (DNS per resolver class) and 0226 (trace, Path MTU). Release
row R5 asks that the session format does not block IPv6. Today a path is IPv4 only: `LinkState`
has `ipv4` and `gateway` (`Ipv4Addr`), a `Sample` has `gw`, `isp`, `net`, `tcp`, `dns`, and the
stored `state` (`PathState`) comes from these probes.

Facts that limit the design:

1. The session format rule (docs/CONTRACTS.md "Session format", task 0308): a new field is
   `Option` or `#[serde(default)]`; a reader ignores fields it does not know (no
   `deny_unknown_fields` on `Sample` or `LinkState`, also not in v0.13.0); a renamed field, a
   removed field or a field with a new meaning needs a version step of `v`.
2. A known field with a value the reader cannot parse makes the whole line malformed. v0.13.0
   reads `link.gateway` as `Ipv4Addr`; master reads `dns.server` as `Ipv4Addr`. An IPv6 string in
   such a field loses the whole sample for that reader.
3. `PathState` has no `#[serde(other)]` variant. A new variant in `state` makes an older reader
   drop the line.
4. Many providers give no IPv6. Routers often drop ICMPv6 echo to their own link-local address.
   Broken IPv6 makes apps wait before they fall back to IPv4 (Happy Eyeballs, H21): users see
   "slow internet" while every IPv4 probe is fine.

## Decision

IPv6 results are new optional fields of the same `Sample` (one tick, one path), next to the IPv4
fields. The layer verdict and the incidents come from the IPv4 fields only, with today's rules.
IPv6 is separate evidence that makes its own findings; it is never merged into one path state.

### Fields (names, types, units)

Written only by a writer with IPv6 probing; absent in every session written before.

| Field | Type | Unit, meaning |
|---|---|---|
| `link.ipv6` | `Option<Ipv6Addr>` | The global address used for the probes (not tentative, not `dadfailed`, not deprecated). |
| `link.ipv6_dad_failed` | `bool`, `#[serde(default)]` | The monitor's own global address failed duplicate address detection (`IFA_F_DADFAILED` in `/proc/net/if_inet6`). |
| `link.gateway6` | `Option<Ipv6Addr>` | Next hop of the IPv6 default route of this interface (`/proc/net/ipv6_route`), usually `fe80::/10`; its scope is the interface of the path. |
| `gw6` | `Option<ProbeResult>` | ICMPv6 echo to `gateway6`; `rtt_ms` in ms, as `gw`. |
| `net6` | `Option<MultiResult>` | ICMPv6 echo to the IPv6 internet targets; `ok` of `of`, median `rtt_ms` in ms, as `net`. |
| `tcp6` | `Option<MultiResult>` | TCP connect over IPv6, as `tcp`. |
| `dns6` | `Option<ProbeResult>` | AAAA query over IPv6 transport; `ok` for NOERROR and NXDOMAIN, as `dns`; `server` is an IPv6 address. |
| `state6` | `Option<PathState>` | The IPv6 state of the path in this tick, from the fields above, with the existing variants. |

Rules for the fields:

1. Every field is `Option` with `skip_serializing_if = "Option::is_none"`, or a `bool` with
   `#[serde(default)]` that is not written when false. No version step: `v` stays
   `SCHEMA_VERSION` 1.
2. An existing stored field keeps its IPv4 meaning and its `Ipv4Addr` type, so it can carry IPv4
   values only (fact 2): `link.ipv4`, `link.gateway`, `gw`, `isp`, `net`, `tcp`, `dns` (also
   `ProbeResult.server`), `state`, and `NetworkFingerprint.gateway_ip` and `isp_hop` (stored in
   `NetworkInfo` events; `Ipv4Addr` also in v0.13.0). An IPv6 address goes only into a new field
   of type `Ipv6Addr`. The types keep this rule; no code review has to.
3. `state6` uses the existing `PathState` variants with a per-family meaning: `no_ip` = no usable
   global IPv6 address or no IPv6 default route; `lan_down` = neither `gateway6` nor any IPv6
   internet target answers; `wan_down` = `gateway6` answers and no IPv6 internet target answers;
   `dns_down` = IPv6 internet answers, `dns6` does not. A `gateway6` that does not answer while
   the IPv6 internet answers is `ok`: the router filters ICMPv6 echo (the FS A7 rule per family).
   `link_down` is shared with IPv4: when the link is down, `state6` is absent and `state` says
   `link_down`.
4. A new `PathState` variant (in `state` or `state6`) needs a version step (fact 3), and the new
   reader keeps a reader for the old form, as CONTRACTS.md says.
5. Absent means "not measured in this tick" (`ipv6 = "off"`, a tick between IPv6 probes of the
   light profile, or an observer fault of rule 7). It is never counted as fine or as bad.
   `state6 = no_ip` with no probe fields means "measured: no IPv6 here"; no IPv6 probe is sent
   then.
6. A later field by the same rule (for example `isp6`, `dns6_class`) needs no new ADR.
7. **Observer faults are not IPv6 faults.** When `link.ipv6_dad_failed` is true, the monitor's own
   address is unusable: `state6` is absent (not `no_ip`), no IPv6 probe is sent, and the report
   gives an observer note (0228 scenario 5, detail in task 0230), never "no IPv6 on this network"
   and never `f_ipv6_broken`. A local send error of an IPv6 probe (the socket cannot open, bind or
   send: for example `bind_failed`, `send_failed`, a permission error of the ping socket) is not
   packet loss: that probe does not count as lost, a tick whose IPv6 probes all fail locally has
   `state6` absent, and such errors over `V6_BROKEN_MIN_S` give an observer note. Only a probe
   that left the host and got no reply (or an ICMPv6 error from the network) counts as loss.
   IPv4 has the same rule (one function, task 0500): a local error is not loss and is left out of
   the sample. A tick with no internet probe left is recorded as `unknown` (not-measured time,
   never an outage); a gateway not measured is never `lan_down`.

Why an old reader loads such a session: `Sample` and `LinkState` have no `deny_unknown_fields`,
so serde skips `gw6`, `net6`, `tcp6`, `dns6`, `state6`, `link.ipv6`, `link.ipv6_dad_failed` and
`link.gateway6`; the line has `v = 1`, so `stored_line::readable` accepts it; rule 2 keeps every
field that the old reader knows parseable. This is the first bullet of CONTRACTS.md "Session
format". The old reader then gives the IPv4 result that the new reader gives.

### How a dual-stack path is judged

1. The layer verdict (`classify::verdict`), the episodes, the incidents and their counts read the
   IPv4 fields only. They do not read `state6`. A session without `*6` fields (every session
   today, every golden fixture) gives the same verdicts and the same snapshots as today.
2. IPv6 makes findings at session level (message findings with a `Msg` code, as `f_degraded`),
   beside the IPv4 incidents, never a second incident for the same ticks. IPv6 ticks inside an
   IPv4 episode of the same path do not count for an IPv6 finding: when both families fail
   together, the IPv4 verdict stands (for example one `router_problem` on a router reboot).
3. **IPv6 down, IPv4 up: `f_ipv6_broken`.** IPv6 is bad (`state6` not `ok` or `degraded`) for at
   least `V6_BROKEN_MIN_S` seconds of measured ticks while `state` is `ok` or `degraded` at the same
   ticks, on every path that had a global address in the session. It is a network finding. Its
   location parameter is one of two values:
   - `upstream`: `gateway6` answers and the IPv6 internet does not. No IPv6 ISP hop is probed, so
     the router's own IPv6 upstream (its WAN route or delegated prefix) and the provider cannot be
     told apart, as ADR 0009 says for an unseen IPv4 ISP hop. The text never names the provider
     alone.
   - `ipv6_gateway`: `gateway6` does not answer and the IPv6 internet does not answer too, or the
     IPv6 default route was lost while the address stayed (`no_ip` after `ok`). The text hedges:
     the IPv6 gateway may filter ICMPv6 echo; for a lost route: "the IPv6 default route expired;
     the gateway may have stopped router advertisements, or this host did not receive them".

   The headline keeps the IPv4 sentence and adds a second one, made only by `verdict::headline`
   (text: Q1). So the session is not shown as healthy, and it is not a generic outage. Incident
   counts do not change.
4. **IPv6 down on one path only: `f_ipv6_path`.** When IPv6 fails by rule 3 on one path while
   another path has a global address and its IPv6 works, the finding is `f_ipv6_path` with the
   interface name, not `f_ipv6_broken`: the fault is on that path's own side (Wi-Fi or wired), as
   the cross-path logic of ADR 0010, per family.
5. **IPv4 down, IPv6 up.** The IPv4 verdict stands (`line_problem`, `internet_problem` or
   `upstream_problem` by today's rules), with its confidence. The finding of the episode gets one
   evidence line with the measured fact only: "IPv6 internet answered during this outage on
   <paths>". It names no cause and no element. Why: a cause such as "the provider's IPv4 part
   (CGNAT, DS-Lite), not the line" contradicts a `line_problem` verdict in the same incident, and
   the IPv4 rules must not change. A fact does not contradict a verdict; the reader sees both.
   Whether a cause text is added for some verdicts is Q3.
6. **No IPv6 on the network** (no global address, or no IPv6 default route for the whole session,
   and no observer fault of rule 7): one note "no IPv6 on this network"; no fault; no IPv6
   probes. Where it shows: Q2.
7. No new `Verdict` and no new `Element` value. `Verdict` names the layer where the IPv4 paths
   broke; a one-family result is a message finding. The new `Msg` codes (`f_ipv6_broken`,
   `f_ipv6_path`, the "no IPv6" note, the observer notes of rule 7) reach every surface: headline,
   Markdown, support pack (EN and natural UK), advice, alerts, web (AGENTS.md "Hit every
   surface").
8. **Masking applies per family.** The existing masking conditions (power save, monitor gaps,
   observer incidents, busy channel) make `f_ipv6_broken` and `f_ipv6_path` inconclusive when they
   cover the IPv6-bad time, as they do for IPv4 findings. The finding then names the condition and
   does not blame the network.

### Hard cases

1. **Global address, no IPv6 default route.** `state6 = no_ip`; no probes. For the whole session:
   the note of rule 6. After the route was there: bad ticks for rule 3 (`ipv6_gateway`, with the
   hedged text: Wi-Fi power save on this host can drop multicast router advertisements), and
   rule 8 applies.
2. **IPv6 via a different gateway than IPv4.** `gw6` probes `link.gateway6`, never
   `link.gateway`. The text says "the IPv6 gateway", not "the router": the two can be different
   devices. A `gw6` result never changes the IPv4 router evidence.
3. **NAT64 / DNS64.** IPv6 internet targets are literal native IPv6 addresses from config, never
   names, so a DNS64 answer cannot send `net6` or `tcp6` to a NAT64 prefix (`64:ff9b::/96` or a
   network-specific prefix); the config check refuses such a target. A synthesized AAAA in
   `dns6` is a server answer: `ok`. A path with no IPv4 address at all (IPv6-only with NAT64)
   stays IPv4 `no_ip` by today's rules; 1.0 judges IPv4 only (how the report names it: Q4).

## Consequences

* Good: sessions with IPv6 stay version 1. v0.13.0, master and every later 1.x reader load them
  and give the IPv4 result.
* Good: IPv4 verdicts, incident counts and golden files do not change when IPv6 lands.
* Good: one tick, one path: the IPv4 and IPv6 results of a path are aligned in time by design.
* Good: H21 "broken IPv6" gets a named result instead of a healthy report.
* Good: the `Ipv4Addr` type of the stored IPv4 fields keeps rule 2 at compile time.
* Bad / cost: eight new fields.
* Bad / cost: `state6` reuses IPv4 variant names with a per-family meaning (rule 3).
* Bad / cost: an IPv6-only path is not judged in 1.0.
* Bad / cost: rule 5 gives a fact, not a cause; a `line_problem` with working IPv6 stays a
  `line_problem`.

## Alternatives considered

* A second path key (interface, family): every surface, the cross-path rules and the episodes
  would see four paths instead of two; an IPv6 path would make its own incidents and duplicate a
  router reboot. An old reader would show the IPv6 path as a third interface.
* One merged `state` for both families: changes the meaning of `state` (a version step), and a
  provider without IPv6 or a router that filters ICMPv6 would change IPv4 verdicts.
* New `PathState` variants (for example `ipv6_down`) in `state`: an older reader drops every line
  that has one (fact 3). Needs a version step for no gain.
* A new `Verdict` value `ipv6_problem`: the layer verdict is about where the IPv4 paths broke; a
  one-family result is not a layer, and a new value changes `all_ok` sessions in every surface.
* Element `isp` for `gateway6` answers: blames the provider for a router that lost its own IPv6
  upstream; no IPv6 ISP hop is probed (ADR 0009).

## Fit with the tasks

* 0228 (IPv6 probing): this ADR is its "ADR that records the per-family design". 0228 chose the
  same `Sample` (its recommended option). Gaps to add to 0228: `state6`; `link.ipv6_dad_failed`
  and rule 7; `f_ipv6_path` (rule 4); `upstream` instead of element `isp` (rule 3); rule 5; the
  NAT64 check of hard case 3. ARCHITECTURE R10 still says "per-family paths"; 0228 changes it to
  this ADR (its Done when). If 0228 must differ, it writes a new ADR that supersedes this one.
* 0235 (`IpAddr` types): coordinator decision 2026-12-08: every stored IPv4 field of rule 2 keeps
  `Ipv4Addr`; 0235 changes only types that are not stored (the probe API, config, internal code),
  with this ADR as the reason that 0235 allows.
* 0224 (DNS per resolver class): the resolver set for `dns` holds IPv4 servers only
  (`ProbeResult.server` stays `Ipv4Addr`). An IPv6 resolver goes to `dns6`; its class and answer
  fields come by rule 6. No other conflict.
* 0226 (trace, Path MTU): IPv4 only in 1.0; no conflict. Its new event kinds load in older
  readers as `EventKind::Unknown` (`#[serde(other)]`, also in v0.13.0). An IPv6 trace later adds
  an optional family field by the same rule.

## Open questions for the owner (decide before 0228 starts)

Owner answers 2026-12-08: Q1, Q2 and Q4 as recommended. Q3 and Q5 take the recommended defaults
(the coordinator chose them; both are easy to change later).

* Q1. The second headline sentence for `f_ipv6_broken`. Recommended: EN "IPv6 does not work,
  IPv4 works: apps can wait a few seconds before they use IPv4." UK "IPv6 не працює, IPv4
  працює: застосунки можуть чекати кілька секунд, перш ніж перейти на IPv4."
* Q2. The note "no IPv6 on this network": in every session, or only in the details? Recommended:
  only in the details and the support pack; many providers give no IPv6, and it is not a fault.
* Q3. A cause text that names CGNAT or DS-Lite for rule 5. Recommended: no cause text in 1.0;
  only the fact of rule 5. Later, at most for `internet_problem` and `upstream_problem`, never for
  `line_problem`.
* Q4. An IPv6-only (NAT64) path. Recommended: both a `check` item and one report note "this path
  is IPv6-only; linkwatch 1.0 does not judge it", so the report names what is unknown instead of
  showing IPv4 `no_ip` episodes as the only result.
* Q5. `V6_BROKEN_MIN_S` and the result for a filtered `gateway6`. Recommended: 120 s of IPv6-bad
  time (120 measured ticks in the default profile, 24 in the light profile, which probes IPv6
  every 5 s; above short router restarts, far below the 2-hour case of 0228 scenario 1), a named
  constant in `classify::limits`; for `ipv6_gateway` the hedged text of rule 3 and, if 0228 records an
  attribution for it, confidence at most `medium`.

## Addendum 2026-12-09: collect only before 1.0 (owner decision D2)

The owner decided (questionnaire D2) that IPv6 is collect only before 1.0: linkwatch records
IPv6 reachability and RTT per path, and makes no IPv6 verdict, cause, `Attribution`, headline
sentence or finding. The analyzer is frozen. This addendum changes no rule of the field design
above; it moves the judging part to after 1.0.

1. **Before 1.0 (tasks 0228 part A and 0462):** the probes (ICMPv6 echo to `gateway6` and the
   IPv6 internet targets, TCP connect over IPv6, an AAAA query over IPv6, each with an explicit
   timeout), `[targets] ipv6 = "auto" | "off"`, and the fields of the table above with `state6`.
   With `ipv6 = "off"`, with no usable global address, or with nothing to probe, no IPv6 packet
   is sent. A round has a hard time limit (probe timeout + 50 ms) and runs beside the IPv4
   probes, so it never holds the tick; a round over the limit is absent ("not measured", rule 5).
   Rule 7 is kept at the probe level: a local error code (socket, bind, local connect, send,
   permission, no device, no source address) is not loss (`probe::v6::is_local_error`).
2. **After 1.0:** "How a dual-stack path is judged" rules 2 to 8 (`f_ipv6_broken`,
   `f_ipv6_path`, the rule 5 evidence line, the "no IPv6" and observer notes, masking per family)
   and Q1 to Q5. Their surfaces (headline, Markdown, support pack, advice, alerts, web, locales)
   come with them. Judging rule 1 holds now: no verdict reads an IPv6 field.
3. **Open for task 0462:** how the new fields enter `Sample` and `LinkState`. Either one
   `#[serde(flatten)]` struct per type (one new line in each of about 32 struct literals; the
   JSON names stay as in the table; cost: flatten makes reading a session slower), or direct
   fields (3 to 5 new lines in each literal). Task 0462 measures the read cost and chooses.

## Addendum 2026-12-10: task 0462 (fields, error codes by stage, tick)

1. **Error codes by stage (review 0228 r1 f1, r2 f1, f3).** The same errno is local at one stage
   and an answer of the network at another (`probe::v6::code_at`):
   - local, not loss (rule 7): `socket`, `bind_device`, a UDP or ICMPv6 `connect` (it sends
     nothing), the first `send`, and a TCP `connect(2)` that fails at once, before EINPROGRESS
     (a local `prohibit` or `blackhole` route, an LSM or BPF denial: EACCES, EPERM, EINVAL). The
     TCP connect is non-blocking by hand (`probe::tcp6`) so this stage is known. Every error of
     that first call is local: ENETUNREACH or EHOSTUNREACH there (a local `unreachable` route,
     no default route) is `connect_failed` (review 0462 r1 f4).
   - loss: after the request left the host, EACCES or EPERM is `prohibited` (ICMPv6 Destination
     Unreachable codes 1, 5, 6, or a TCP reject); another TCP error after EINPROGRESS is
     `tcp_failed`; a recv error is `recv_failed`.
   Known limit (r2 f2): a local OUTPUT rule `REJECT --reject-with icmp6-adm-prohibited` gives
   `prohibited` at recv, as a router reject does.
2. **Fields.** Addendum item 3: one `#[serde(flatten)]` struct per type (`Sample6`, `Link6`).
   Read cost on the CI host (dev profile, 345,600 sample lines, best of 3): without IPv6 values
   9.404 s direct, 9.589 s flatten (1.02); with IPv6 values 12.554 s direct, 13.230 s flatten
   (1.05). The envelope already buffers its record, so the inner flatten costs little.
3. **`dns6.server` is not stored; `dns6_class` is.** The table above says it is an IPv6
   address, but `ProbeResult.server` is `Ipv4Addr` (rule 2). The field stays empty; a later
   field (`dns6_server`, rule 6) can add it. By rule 6, `dns6_class` (optional, set when `dns6`
   is) says which kind of resolver answered: `host` (an IPv6 server of the host) or `public`
   (a public anycast resolver, when the host has none). Without it a later reader cannot tell
   the two kinds apart (review 0462 r1 f3; coordinator decision, the owner may revert).
4. **The tick.** A path gets the IPv6 round when the link is present, up and has carrier,
   `ipv6 = "auto"`, and DAD did not fail; this does not depend on IPv4. `state6 = no_ip` with no
   probe when the path has no usable global address or no IPv6 default route with a next hop.
   A probe with a local error is left out of `gw6`, `dns6` and the `of` count of `net6` and
   `tcp6`; a round of local errors only, or over the limit, is absent. No internet result
   (`net6` and `tcp6` absent): `state6` absent. `tcp6` runs on TCP ticks, `dns6` on DNS ticks.
   The AAAA resolver of a path: the IPv6 servers of its own link, then the global ones (no
   link-local server), else the default IPv6 internet targets, which are public resolvers; in
   turn by round. Each path has its own list: a path never asks a server of another link
   (review 0462 r1 f1). No IPv6 RTT counts for the tick overrun. With `ipv6 = "off"` the link
   state is read without its IPv6 part, and no sample or `link_change` stores one (r1 f2).
5. **Upgrade.** A stored configuration without `[targets] ipv6` measured as `off`, and one
   without `internet6` or `tcp6` opens a new session (task 0480 list, reject 2).
