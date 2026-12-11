---
id: 0224
title: N6: DNS probes per resolver class (router, provider, public) with answer classes (SERVFAIL, REFUSED, timeout)
status: done
priority: p2
size: m
depends: 0235
branch:
---

## Why

Owner 2026-12-08: the design below is approved as written (spec yes: additive optional `Sample.dns_class` and `Sample.dns_answer`, causes `dns_router`, `dns_provider`, `dns_all`, round robin at the same query rate). Model: Opus.

Plan: [docs/DIAGNOSTICS-METHODS.md](../../docs/DIAGNOSTICS-METHODS.md), layer "services".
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

## State table (task 0224, before code)

R = router class, P = provider class, U = public class. "Fails" = two failures in a row of one
class (`DNS_FAILS_TO_COUNT`, now per class). Cause rule: `analyze/attribution/network.rs`.

| Case | Resolver set / sample | Path state | Cause | Pack ask |
|---|---|---|---|---|
| s1 provider outage | R `servfail`, P `servfail`, U `ok`, ICMP ok | `dns_down` (P streak 2) | `dns_provider` | `dns_resolver_check` to the ISP, counts per class |
| s2 router relay hangs | R `timeout`, P `ok`, U `ok` | `dns_down` (R streak 2) | `dns_router` | `dns_router_check` to the admin (router), not the ISP |
| s3 NXDOMAIN | answer `nxdomain`, `ok` | `ok` | none | none |
| s4 DNS and ICMP fail | every class fails, internet ICMP fails | `wan_down` (lower layer) | none: facts only for a `dns_down` episode | ISP line ask, as today |
| s5 one public refusal | U `refused` once, then `ok` | `ok` (streak 1) | none (1 < `DNS_CLASS_FAILS_MIN`) | none |
| all classes fail, ICMP and TCP ok | R, P, U fail | `dns_down` | `dns_all` (needs 2 measured classes and a TCP answer) | `dns_resolver_check` to the ISP |
| gateway silent on port 53 | router tries: no reply while the gateway answers ICMP | not recorded (`dns` none) | after `ROUTER_DNS_TRIES` tries: no R class | none |
| provider server = gateway | gateway in the lease list | R class only (no try), P has the other servers | as above | as above |
| transparent proxy | every address answers | `ok` | none (same as today; 0230 later) | none |
| `[targets] dns_servers` set | they are the U class (gateway and lease addresses keep their class) | | | |
| IPv6-only resolver | not in the set (IPv4 probe, ADR 0012 additive) | class missing: unknown, never good | none | none |
| old session (no `dns_class`) | one class, the old rule | as before | none | `dns_resolver_check`, as before |

Rate: one query per path per `dns_s` slot (round robin over the classes of the path, then over
the servers of the class); a router try uses the slot of the R class.

## Done when

- [x] Samples carry `dns_class` and `dns_answer`; old sessions load unchanged; golden files do not change.
- [x] The query rate per path is the same as on master (a test on the rotation).
- [x] Causes `dns_router`, `dns_provider`, `dns_all` with named limits; rows for scenarios 1-5 pass; scenarios 1-2 fail on master.
- [x] Every surface: headline, Markdown, support pack ask per class EN and natural UK, advice, alert, locales, ts-rs bindings, `dist`; H14 "future" line updated; CHANGELOG.
  The live alert and the live advice name no DNS class (the live verdict has no DNS cause; the
  analyzer is frozen): the coordinator accepted this (2026-12-08).

## How to check

`TARGET_VOLUME=lw-target-0224 scripts/ci.sh --docker`.
Files you own: `crates/lw-sense/src/probe/{dns,dns_set,mod}.rs`, `crates/lw-sense/src/link.rs`, `crates/lw-run/src/tick.rs`, `crates/lw-run/src/tick/**`, `crates/lw-config/src/**`, `crates/lw-model/src/model.rs`, `crates/lw-core/src/classify/**`, `crates/lw-core/src/classify.rs`, `crates/lw-core/src/analyze/attribution/**`, `crates/lw-core/src/analyze/attribution_tests.rs`, `crates/lw-core/src/verdict/**`, `crates/lw-router/src/advice.rs`, `crates/lw-support-report/src/**`, `src/web/ui/src/{locale_en,locale_uk}.ts`, `src/web/ui/src/api/**`, `src/web/ui/dist/**`, `docs/{HOST-ISOLATION-SCENARIOS,INCIDENT-ATTRIBUTION}.md`, `CHANGELOG.md`, `tasks/done/0224-*.md`.

## Result (task 0224)

- [x] Owned files changed: `crates/lw-model/src/{dns_class,lib,model}.rs`;
  `crates/lw-sense/src/{resolvers.rs,probe/{dns,dns_set,dns_set_tests,dns_answer_tests,mod}.rs}`;
  `crates/lw-config/src/config.rs`, `config/tests.rs`; `crates/lw-run/src/tick.rs`, `tick/dns_slot.rs`;
  `crates/lw-core/src/{classify/**,analyze/attribution*,analyze/stages/{episodes,facts}.rs,analyze/ingest.rs,analyze/tests/dns_class.rs,pack_rules.rs,pack_rules/{asks,dns_causes}.rs,pack_rules/tests*,verdict/**}`;
  `crates/lw-support-report/src/{asks.rs,facts.rs (one line),i18n/{ask,headline}.rs,tests/ask_words.rs}`;
  `crates/lw-router/src/advice.rs`; `src/web/ui/src/{locale_en,locale_uk,report}.ts`, `src/web/ui/src/api/*`,
  `src/web/ui/dist/*`; `testdata/compat/{api-fields,session-fields}.txt`; Sample literals (`dns_class: None,
  dns_answer: None`) in the granted test files; docs H14, IA §9 row 12, DIAGNOSTICS-METHODS; CHANGELOG.
- Golden diff: none.
- Review r1 (round 2): `Sample.dns_used`; only a used class makes `dns_down` (f1); no class streak
  after an internet outage (f3); the episode counts the streak that opened it
  (`analyze/stages/dns_tally.rs`, f2); no provider class and router SERVFAIL -> `dns_provider`
  (f4); each DNS ask quotes its own cause (`pack_rules/ask_times.rs`, f5). Also
  `docs/CONTRACTS.md`, `examples/linkwatch.toml`.
