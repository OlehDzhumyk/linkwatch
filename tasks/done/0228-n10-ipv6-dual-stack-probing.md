---
id: 0228
title: N10: IPv6 dual-stack probing (ARCHITECTURE R10, ROADMAP "Before 1.0")
status: done
priority: p2
size: l
depends: 0224, 0226, 0235
branch: t3/w60-0228
---

## Why

Plan: [docs/DIAGNOSTICS-METHODS.md](../../docs/DIAGNOSTICS-METHODS.md), layer "ISP and internet".
Data shape and judging rules: [ADR 0012](../../docs/adr/0012-ipv6-is-additive.md) (fields, `state6`, observer rule, `f_ipv6_broken` / `f_ipv6_path`, open questions Q1-Q5); it replaces the ADR choice in step 2.
Ids: FS = FAILURE-SCENARIOS, IA = INCIDENT-ATTRIBUTION §7 and §10, H = HOST-ISOLATION-SCENARIOS.
There is no IPv6 probing (ROADMAP "Before 1.0", ARCHITECTURE P9 and R10). Broken IPv6 makes apps
wait before they fall back to IPv4 (Happy Eyeballs), and users see "slow internet" while every
IPv4 probe is fine (H21 "broken IPv6").

1. **Feasibility.** Possible where the home has IPv6; partly, because many providers give none.
   Then the result is "no IPv6", never a fault. Limits: no NAT, so the probes use the host's global
   address; routers often filter ICMPv6 echo; the gateway is a link-local address with a scope id.
2. **How.**
   - Model (P9): addresses become `IpAddr` where a family can vary; `LinkState` gets an optional
     global IPv6 address and `gateway6`. Decide in an ADR: IPv6 as extra probe fields in the same
     `Sample` (recommended: one tick, one path, aligned ticks, an additive session format) or as a
     second path key (interface, family).
   - Sources: `/proc/net/if_inet6` (address, scope, flags such as `IFA_F_DADFAILED`, `deprecated`),
     `/proc/net/ipv6_route` (default route via `fe80::/10`). ICMPv6 echo:
     `socket(AF_INET6, SOCK_DGRAM, IPPROTO_ICMPV6)` (unprivileged: `net.ipv4.ping_group_range` also
     covers IPv6 ping sockets), `SO_BINDTODEVICE`, scope id = ifindex for the link-local gateway.
     DNS AAAA over IPv6 transport (reuse 0224's resolver set); TCP connect over IPv6.
   - Config: `[targets] ipv6 = "auto" | "off"`; IPv6 internet targets in config docs; tests use
     only `2001:db8::/32` (RFC 3849).
   - Core: classify per family. A new finding `f_ipv6_broken` (location `upstream` or
     `ipv6_gateway`, no new Element; ADR 0012) when IPv4 is fine and IPv6 internet fails at least
     `V6_BROKEN_MIN_S` while a global IPv6
     address exists. When both families fail together, the IPv4 verdict stands and no second
     incident is made. Whether this needs a new `Verdict` or `Element` value is part of the ADR;
     every new value reaches all surfaces.
   - Capability: none new. Cost: with IPv6 present, +2 ICMP per tick per path (gateway6,
     internet6); the light profile probes IPv6 every 5 s.
3. **Scenarios.**
   1. Broken IPv6 at the provider (H21). Setup: a global address exists; IPv4 fine; IPv6 internet
      100 % loss for 2 hours; the IPv6 gateway answers. Result: `f_ipv6_broken`, location `upstream`;
      IPv4 verdict `all_ok`; a second headline line. Surfaces: headline, Markdown, support pack ask
      that names the router's IPv6 upstream or the provider (EN and UK), advice "turn IPv6 off in
      the router until IPv6 works again; check the router's IPv6 WAN settings, then ask the
      provider", alert.
   2. Router reboot. Both families fail on both paths. Result: one `router_problem` incident, no
      duplicate from IPv6.
   3. Negative: no IPv6 (no global address, no default route). Result: one note "no IPv6 on this
      network"; no fault; no probes sent.
   4. Negative: the router drops ICMPv6 echo to its own link-local address, IPv6 internet fine.
      Result: gateway loss does not blame the router (the FS A7 rule per family).
   5. Negative: IPv6 DAD failed on the monitor (duplicate address). Result: observer note, not a
      network fault (detail in 0230).
4. **Test plan.** Parser tests for `if_inet6` and `ipv6_route`; classify table per family; an
   analyzer test with synthetic IPv6 fields for scenarios 1-4. Golden files do not change (old
   sessions have no IPv6 fields). Fails on master: scenario 1 is invisible.
5. **Core** (ROADMAP "Before 1.0"). Order: last core task (largest). It depends on 0224 and 0226
   because all three change `crates/lw-sense/src/probe/`. Split into commits: model, probes,
   classify, surfaces.

## Done when

Scope after owner decision D2 (collect only) and the coordinator decision 2026-12-09:
part A is this branch; part b: task 0462 (the `Sample`/`LinkState` fields, link-state reading
and the tick wiring).

- [x] An ADR records the per-family design (ADR 0012) and the collect-only addendum; ARCHITECTURE R10 updated.
- [x] IPv6 probes for gateway, internet, DNS (AAAA) and TCP with explicit timeouts and a round time limit (`crates/lw-sense/src/probe/v6.rs`, `icmp6.rs`, `dns6.rs`); `ipv6 = "off"` sends nothing (test with a fake that counts sends).
- [x] ADR 0012 rule 7 at probe level: a local send error is not loss (test).
- [x] `[targets] ipv6 = "auto" | "off"` in config and `examples/linkwatch.toml`.
- [x] Arch 15 f5: resolvers.rs and calibrate.rs warn when they drop an IPv6 entry.
- [x] CHANGELOG.
- [x] part b: task 0462 (fields, `state6`, link-state reading, tick wiring, session-fields list).

## Follow-ups

- After 1.0, owner D2: `f_ipv6_broken`, `f_ipv6_path` and the no-duplicate rule; rows for scenarios 1-5 (scenario 1 fails on master).
- After 1.0, owner D2: every surface (headline, Markdown, support pack EN and UK, advice, alerts, web, locales, ts-rs bindings, `dist`); ROADMAP "IPv6 probing" item done.
- Done in 0462: IPv6 internet and TCP targets in config (`internet6`, `tcp6`; documentation addresses only in tests, `2001:db8::/32`) and the NAT64 refusal of ADR 0012 hard case 3; the IPv6 resolver of `dns6`.
- Done in 0462: the 0434 hot-added path gets IPv6 too: it goes through the same `probe_iface` of `crates/lw-run/src/tick.rs`, so the wiring must call `probe::v6::round` there.

## How to check

`TARGET_VOLUME=lw-target-0228 scripts/ci.sh --docker`.
Files you own: `crates/lw-model/src/**`, `crates/lw-sense/src/probe/**`, `crates/lw-sense/src/link.rs`, `crates/lw-config/src/**`, `crates/lw-run/src/**`, `crates/lw-core/src/classify/**`, `crates/lw-core/src/classify.rs`, `crates/lw-core/src/analyze/**`, `crates/lw-core/src/verdict/**`, `crates/lw-router/src/advice.rs`, `crates/lw-support-report/src/**`, `src/web/ui/src/**`, `src/web/ui/dist/**`, `docs/adr/**`, `docs/{ARCHITECTURE,ROADMAP}.md`, `CHANGELOG.md`, `tasks/done/0228-*.md`.

## Owner decision 2026-12-09

Questionnaire D2: IPv6 is collect only before 1.0. Record IPv6 reachability and RTT per path; no IPv6 verdict, cause or Attribution (the analyzer is frozen).
