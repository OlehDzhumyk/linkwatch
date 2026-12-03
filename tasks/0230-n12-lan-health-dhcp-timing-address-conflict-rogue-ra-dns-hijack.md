---
id: 0230
title: N12: LAN health: DHCP time to address, address conflict, rogue IPv6 RA, DNS answer rewriting and interception
status: todo
priority: p3
size: m
depends: 0224, 0133
branch:
---

## Why

Plan: [docs/DIAGNOSTICS-METHODS.md](../docs/DIAGNOSTICS-METHODS.md), layer "LAN".
Ids: FS = FAILURE-SCENARIOS, IA = INCIDENT-ATTRIBUTION §7 and §10, H = HOST-ISOLATION-SCENARIOS.
What exists: gateway MAC change and rogue DHCP or gateway (FS A15, A16, `crates/lw-security`), DNS
answers with private addresses (`check_dns`), the cause `dhcp` for `no_ip` episodes (IA A27). The
four methods below share the detector crate `lw-security` and the LAN view.

1. **Feasibility.** Partly possible, no router access.
   - DHCP time to address: possible from existing samples (carrier up → first sample with an
     address). The DHCP server's own reply time needs a DHCP client socket: not planned.
   - Address conflict: IPv6 DAD failure is possible (`IFA_F_DADFAILED` in `/proc/net/if_inet6`).
     IPv4 conflict needs `AF_PACKET` and `CAP_NET_RAW` and a service change
     (`RestrictAddressFamilies`): not planned by default.
   - Rogue RA: possible with rtnetlink (`RTM_GETROUTE`, `AF_INET6`; default routes with
     `rtm_protocol = RTPROT_RA`; distinct link-local gateways on one link), plus RDNSS options from
     the `RTNLGRP_ND_USEROPT` group. Unprivileged.
   - DNS rewriting: query a random label under a reserved name (RFC 6761 `.invalid`, or RFC 2606
     `example.com`); an address in the answer = NXDOMAIN rewriting. Interception: ask each resolver
     class (0224) for a "which resolver am I" name; when the `public` class reports the provider's
     resolver, port 53 is intercepted. Limits: the "which resolver" names are third-party services
     (config list, empty by default).
2. **How.** `crates/lw-security/src/` new files `ra.rs`, `dns_rewrite.rs` (pure detectors);
   `crates/lw-sense/src/rtnl.rs` (route dump and user-option group); the DHCP timing is an analyzer
   statistic (`stages/iface_report.rs`: time to address p50/p95 per path) with finding
   `f_dhcp_slow`. New security events: `rogue_ra` (high), `dad_failed` (high), `dns_rewrite` (low),
   `dns_intercept` (low). Capability: none new. Cost: one route dump per minute; one extra DNS query
   per 10 minutes per path.
3. **Scenarios.**
   1. Slow DHCP. Setup: after each Wi-Fi reconnect the router needs 12 s for a lease. Monitor:
      `no_ip` 12 s after each carrier up. Result: `f_dhcp_slow` with p50/p95; advice "reboot or
      update the router; check the lease pool". Surfaces: findings in web, Markdown, support pack
      (router section, EN and UK).
   2. Rogue RA. Setup: someone plugs a travel router into the LAN; it sends RAs. Monitor: two IPv6
      default routers on `eth0`. Result: `rogue_ra` high; Security panel; alert; advice "find the
      second router".
   3. NXDOMAIN rewriting by the provider. Result: `dns_rewrite` low; support pack note; advice
      "use another DNS server".
   4. Negative: a CDN gives different answers per resolver. Result: no event (the existing
      3-check rule stays).
   5. Negative: a mesh system where the second node sends RAs with the same prefix and router
      lifetime 0. Result: no `rogue_ra`.
   6. Negative (observer): DAD failed on the monitor's own IPv6 address. Result: `dad_failed` as an
      observer note; IPv6 results of that path are blinded (with 0228); no network fault.
4. **Test plan.** Detector tables (synthetic route dumps, DNS answers); analyzer test for the DHCP
   statistic from synthetic samples. Fails on master: none of the four exist.
5. **Peripheral** (security and LAN extras; ROADMAP freezes rogue DHCP). Frozen until after release
   0.14.0 (task 0133). Order: after 0224.

## Done when

- [ ] `f_dhcp_slow` from existing samples; rows for scenario 1 pass.
- [ ] `rogue_ra`, `dad_failed`, `dns_rewrite`, `dns_intercept` detectors with tables for scenarios 2-6.
- [ ] Every surface: Security panel, findings, Markdown, support pack EN and natural UK, advice, alerts, locales, ts-rs bindings, `dist`; FAILURE-SCENARIOS rows added; CHANGELOG.

## How to check

`TARGET_VOLUME=lw-target-0230 scripts/ci.sh --docker` (also with `--no-default-features`).
Files you own: `crates/lw-security/src/**`, `crates/lw-sense/src/{rtnl,lib}.rs`, `crates/lw-sense/src/probe/dns_set.rs`, `crates/lw-run/src/background.rs`, `crates/lw-core/src/analyze/stages/iface_report.rs`, `crates/lw-core/src/analyze/detect.rs`, `crates/lw-router/src/advice.rs`, `crates/lw-support-report/src/**`, `src/web/ui/src/**`, `src/web/ui/dist/**`, `docs/FAILURE-SCENARIOS.md`, `CHANGELOG.md`, `tasks/0230-*.md`.
