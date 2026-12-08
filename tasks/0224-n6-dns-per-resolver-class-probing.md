---
id: 0224
title: N6: DNS probes per resolver class (router, provider, public) with answer classes (SERVFAIL, REFUSED, timeout)
status: todo
priority: p2
size: m
depends: 0235
branch:
---

## Why

Owner 2026-12-08: the design below is approved as written (spec yes: additive optional `Sample.dns_class` and `Sample.dns_answer`, causes `dns_router`, `dns_provider`, `dns_all`, round robin at the same query rate). Model: Opus.

Plan: [docs/DIAGNOSTICS-METHODS.md](../docs/DIAGNOSTICS-METHODS.md), layer "services".
Ids: FS = FAILURE-SCENARIOS, IA = INCIDENT-ATTRIBUTION §7 and §10, H = HOST-ISOLATION-SCENARIOS.
Today `crates/lw-sense/src/probe/dns.rs` asks one server list (`[targets] dns_servers` or the
upstream of `resolv.conf`); NOERROR and NXDOMAIN are `ok`, other codes fail with the code name.
`Sample.dns` does not say which server answered. The `dns` verdict (FS A6) cannot tell "the
router's DNS relay hangs" from "the provider's DNS fails", so the support pack can send a router
fault to the ISP (IA §9 row 12 is partial).

1. **Feasibility.** Possible, no router access. Limits: a transparent DNS proxy (router or ISP)
   can answer for every server address (detection is in 0230); public resolvers rate-limit, so the
   rate stays at today's one query per `dns_s`; DoH or DoT clients on the host are not seen (H14).
2. **How.**
   - Resolver set per path, each with a class: `router` (the gateway, when it answers on port 53),
     `provider` (servers from the DHCP lease or the upstream `resolv.conf`, when they are not the
     gateway), `public` (from `[targets] dns_servers`, else the defaults chosen in config docs).
     One query per DNS slot, round robin over the classes: the cost stays the same.
   - Record: new optional `Sample.dns_class` (`router | provider | public`) and
     `Sample.dns_answer` (`ok | nxdomain | servfail | refused | timeout | bad_reply`), from the
     existing reply parser (`rcode_name`).
   - Core rule (`crates/lw-core/src/classify/` for the verdict, `analyze` for the cause): the
     two-failure rule of `Verdict::Dns` stays. A new cause names the class: `dns_router` (router
     class fails, provider or public answers), `dns_provider` (provider fails, public answers),
     `dns_all` (every class fails while ICMP and TCP to the internet work: port 53 blocked or
     intercepted). Thresholds in `classify::limits` with reasons.
   - Code: `crates/lw-sense/src/probe/dns_set.rs` (new: resolver set and rotation), the probe loop in
     `crates/lw-run/src/tick*`, the cause in `crates/lw-core/src/analyze/attribution/network.rs`.
   - Capability: none (UDP socket with `SO_BINDTODEVICE`). Cost: unchanged query rate.
3. **Scenarios.**
   1. Provider DNS outage (IA §9 row 12). Setup: the provider's resolver returns SERVFAIL for 10
      minutes; the router relays to it; a public resolver works. Monitor: `router` and `provider`
      answers `servfail`, `public` answers `ok`, ICMP fine. Rule: cause `dns_provider`. Result:
      verdict `dns`, network, cause "the provider's DNS fails; other DNS servers work". Surfaces:
      headline, Markdown, support pack ISP ask with counts per class (EN and UK), advice "set a
      public DNS server in the router", alert.
   2. Router DNS relay hangs. Monitor: `router` times out; `provider` (asked directly) and
      `public` answer. Result: verdict `dns`, cause `dns_router`; the support pack ask goes to the
      router, not to the ISP.
   3. Negative: NXDOMAIN for the probe name is `ok` (the server answered), as today. No outage.
   4. Negative: all DNS fails and ICMP to the internet fails too. Result: the lower layer wins
      (line or internet verdict), as today; no DNS cause.
   5. Negative: one public resolver refuses one query (rate limit). Result: below the two-failure
      rule; nothing.
4. **Test plan.** Reply-class table for the parser; classify table for the class rules; an
   analyzer test with synthetic samples for scenarios 1-2. Fails on master: scenarios 1 and 2 give
   `dns` with no class, and the pack sends both to the ISP.
5. **Core** (accuracy of the DNS verdict and of the ISP ask). Order: sixth. 0230 (DNS hijack)
   depends on it. 0228 (IPv6) waits for it because both change `probe/`.

## Done when

- [ ] Samples carry `dns_class` and `dns_answer`; old sessions load unchanged; golden files do not change.
- [ ] The query rate per path is the same as on master (a test on the rotation).
- [ ] Causes `dns_router`, `dns_provider`, `dns_all` with named limits; rows for scenarios 1-5 pass; scenarios 1-2 fail on master.
- [ ] Every surface: headline, Markdown, support pack ask per class EN and natural UK, advice, alert, locales, ts-rs bindings, `dist`; H14 "future" line updated; CHANGELOG.

## How to check

`TARGET_VOLUME=lw-target-0224 scripts/ci.sh --docker`.
Files you own: `crates/lw-sense/src/probe/{dns,dns_set,mod}.rs`, `crates/lw-sense/src/link.rs`, `crates/lw-run/src/tick.rs`, `crates/lw-run/src/tick/**`, `crates/lw-config/src/**`, `crates/lw-model/src/model.rs`, `crates/lw-core/src/classify/**`, `crates/lw-core/src/classify.rs`, `crates/lw-core/src/analyze/attribution/**`, `crates/lw-core/src/analyze/attribution_tests.rs`, `crates/lw-core/src/verdict/**`, `crates/lw-router/src/advice.rs`, `crates/lw-support-report/src/**`, `src/web/ui/src/{locale_en,locale_uk}.ts`, `src/web/ui/src/api/**`, `src/web/ui/dist/**`, `docs/{HOST-ISOLATION-SCENARIOS,INCIDENT-ATTRIBUTION}.md`, `CHANGELOG.md`, `tasks/0224-*.md`.
