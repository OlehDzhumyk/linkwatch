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
| `link.gateway6` | `Option<Ipv6Addr>` | Next hop of the IPv6 default route of this interface (`/proc/net/ipv6_route`), usually `fe80::/10`; its scope is the interface of the path. |
| `gw6` | `Option<ProbeResult>` | ICMPv6 echo to `gateway6`; `rtt_ms` in ms, as `gw`. |
| `net6` | `Option<MultiResult>` | ICMPv6 echo to the IPv6 internet targets; `ok` of `of`, median `rtt_ms` in ms, as `net`. |
| `tcp6` | `Option<MultiResult>` | TCP connect over IPv6, as `tcp`. |
| `dns6` | `Option<ProbeResult>` | AAAA query over IPv6 transport; `ok` for NOERROR and NXDOMAIN, as `dns`; `server` is an IPv6 address. |
| `state6` | `Option<PathState>` | The IPv6 state of the path in this tick, from the fields above, with the existing variants. |

Rules for the fields:

1. Every field is `Option` with `skip_serializing_if = "Option::is_none"`. No version step: `v`
   stays `SCHEMA_VERSION` 1.
2. An existing field keeps its IPv4 meaning and carries IPv4 values only: `link.ipv4`,
   `link.gateway`, `gw`, `isp`, `net`, `tcp`, `dns` (also `dns.server`) and `state`. An IPv6
   address goes only into a `*6` field (fact 2).
3. `state6` uses the existing `PathState` variants with a per-family meaning: `no_ip` = no usable
   global IPv6 address or no IPv6 default route; `lan_down` = neither `gateway6` nor any IPv6
   internet target answers; `wan_down` = `gateway6` answers and no IPv6 internet target answers;
   `dns_down` = IPv6 internet answers, `dns6` does not. A `gateway6` that does not answer while
   the IPv6 internet answers is `ok`: the router filters ICMPv6 echo (the FS A7 rule per family). `link_down` is
   shared with IPv4: when the link is down, `state6` is absent and `state` says `link_down`.
4. A new `PathState` variant (in `state` or `state6`) needs a version step (fact 3), and the new
   reader keeps a reader for the old form, as CONTRACTS.md says.
5. Absent means "not measured in this tick" (`ipv6 = "off"`, or a tick between IPv6 probes of the
   light profile). It is never counted as fine or as bad. `state6 = no_ip` with no probe fields
   means "measured: no IPv6 here"; no IPv6 probe is sent then.
6. A later field by the same rule (for example `isp6`, `dns6_class`, a DAD flag for task 0230)
   needs no new ADR.

Why an old reader loads such a session: `Sample` and `LinkState` have no `deny_unknown_fields`,
so serde skips `gw6`, `net6`, `tcp6`, `dns6`, `state6`, `link.ipv6` and `link.gateway6`; the line
has `v = 1`, so `stored_line::readable` accepts it; rule 2 keeps every field that the old reader
knows parseable. This is the first bullet of CONTRACTS.md "Session format". The old reader then
gives the IPv4 result that the new reader gives.

### How a dual-stack path is judged

1. The layer verdict (`classify::verdict`), the episodes, the incidents and their counts read the
   IPv4 fields only. They do not read `state6`. A session without `*6` fields (every session
   today, every golden fixture) gives the same verdicts and the same snapshots as today.
2. IPv6 makes findings at session level, beside the IPv4 incidents, never a second incident for
   the same ticks. IPv6 ticks inside an IPv4 episode of the same path do not count for an IPv6
   finding: when both families fail together, the IPv4 verdict stands (for example one
   `router_problem` on a router reboot).
3. **IPv6 down, IPv4 up: `f_ipv6_broken`.** IPv6 is bad (`state6` not `ok` or `degraded`) for at
   least `V6_BROKEN_MIN_TICKS` measured ticks while `state` is `ok` or `degraded` at the same ticks,
   and a global address existed in the session. Attribution: network. Element: `isp` when
   `gateway6` answers; `router` when `gateway6` does not answer and the IPv6 internet does not
   answer too, with confidence at most `medium` (routers filter ICMPv6 echo). A route lost while
   the address stays (`no_ip` after `ok`) counts as bad; element `router` (the router sends the
   router advertisements). The headline keeps the IPv4 sentence and adds a second one, made only by
   `verdict::headline`: IPv6 does not work, IPv4 works, apps can wait before they use IPv4. So the
   session is not shown as healthy, and it is not a generic outage. Incident counts do not change.
4. `f_ipv6_broken` needs every dual-stack path to fail. When IPv6 fails on one path only (the
   other path has IPv6 and it works), the finding names that path and its own side (Wi-Fi or wired),
   not `isp`; the cross-path logic of ADR 0010 applies per family.
5. **IPv4 down, IPv6 up.** The IPv4 verdict stands (`line_problem`, `internet_problem` or
   `upstream_problem` by today's rules). The finding of the episode gets one more network cause:
   the IPv6 internet answered during the outage, so the fault is in the IPv4 part of the provider
   (for example its CGNAT or DS-Lite), not in the line. The verdict value does not change.
6. **No IPv6 on the network** (no global address, or no IPv6 default route for the whole session):
   one note "no IPv6 on this network"; no fault; no IPv6 probes.
7. No new `Verdict` value. `Verdict` names the layer where the IPv4 paths broke; a one-family
   result is a finding. A new `Element` or `Attribution` value, if 0228 needs one, reaches every
   surface (AGENTS.md "Hit every surface").

### Hard cases

1. **Global address, no IPv6 default route.** `state6 = no_ip`; no probes. For the whole session:
   the note of rule 6. After the route was there: bad ticks for rule 3 (element `router`).
2. **IPv6 via a different gateway than IPv4.** `gw6` probes `link.gateway6`, never
   `link.gateway`. The text says "the IPv6 gateway", not "the router": the two can be different
   devices. A `gw6` result never changes the IPv4 router evidence.
3. **NAT64 / DNS64.** IPv6 internet targets are literal native IPv6 addresses from config, never
   names, so a DNS64 answer cannot send `net6` or `tcp6` to a NAT64 prefix (`64:ff9b::/96` or a
   network-specific prefix); the config check refuses such a target. A synthesized AAAA in
   `dns6` is a server answer: `ok`. A path with no IPv4 address at all (IPv6-only with NAT64)
   stays IPv4 `no_ip` by today's rules; 1.0 judges IPv4 and the preflight `check` names the path
   as IPv6-only.

## Consequences

* Good: sessions with IPv6 stay version 1. v0.13.0, master and every later 1.x reader load them
  and give the IPv4 result.
* Good: IPv4 verdicts, incident counts and golden files do not change when IPv6 lands.
* Good: one tick, one path: the IPv4 and IPv6 results of a path are aligned in time by design.
* Good: H21 "broken IPv6" gets a named result instead of a healthy report.
* Bad / cost: seven new fields. Rule 2 must be kept by hand, because `IpAddr` (task 0235) can hold
  an IPv6 value in an IPv4 field.
* Bad / cost: `state6` reuses IPv4 variant names with a per-family meaning (rule 3).
* Bad / cost: an IPv6-only path is not judged in 1.0.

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

## Fit with the tasks

* 0228 (IPv6 probing): this ADR is its "ADR that records the per-family design". 0228 chose the
  same `Sample` (its recommended option). Gaps to add to 0228: `state6`; rule 4 (one path only);
  rule 5 (IPv4 down, IPv6 up); the NAT64 check of hard case 3. If 0228 must differ, it writes a
  new ADR that supersedes this one.
* 0235 (`IpAddr` types): conflict. 0235 wants no `Ipv4Addr` in public types of `lw-model`. Then
  the stored `link.ipv4`, `link.gateway` and `ProbeResult.server` can hold an IPv6 value, against
  rule 2. Recommended: keep `Ipv4Addr` on those stored IPv4 fields, with this ADR as the reason
  that 0235 allows; use `IpAddr` in the probe API; the new fields are `Ipv6Addr`.
* 0224 (DNS per resolver class): the resolver set for `dns` must hold IPv4 servers only
  (`dns.server` is `Ipv4Addr` on master, fact 2). An IPv6 resolver goes to `dns6`; its class and
  answer fields come by rule 6. No other conflict.
* 0226 (trace, Path MTU): IPv4 only in 1.0; no conflict. Its new event kinds load in older
  readers as `EventKind::Unknown` (`#[serde(other)]`, also in v0.13.0). An IPv6 trace later adds
  an optional family field by the same rule.
