---
id: 0230
title: N12: LAN health: DHCP time to address, address conflict, rogue IPv6 RA, DNS answer rewriting and interception
status: dropped
priority: p3
size: m
depends: 0670, 0671, 0672
branch:
---

## Why

**The plan is now [docs/design/lan-and-web-collection.md](../docs/design/lan-and-web-collection.md)** (sections 2.2, 2.3, 3 and 9). It decides what linkwatch collects.
This file is the parent of the steps. Where the old plan below differs, the specification is right. The differences:

- The group `RTNLGRP_ND_USEROPT` is silent when NetworkManager or systemd-networkd reads the advertisements. The route dump is the source.
- `/proc/net/if_inet6` does not show a failed automatic address, because the kernel deletes it. The netlink message shows it.
- "Which resolver am I" names are not used. A query to an address with no server shows an interception without a third party.
- NetworkManager already reports a duplicate IPv4 address (reason 64), and the session stores it.
- Findings, advice and alerts are not part of this task. A later task reads the data.

### Old plan (before the specification)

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

- [ ] Decision D2 of section 9 is answered by the owner.
- [ ] Task 0670 is done: failed duplicate check, scope, age, MTU and lease renewals (sections 3.1 and 3.2).
- [ ] Task 0671 is done: IPv6 routers on the link (section 3.3).
- [ ] Task 0672 is done: DNS answers and the two DNS tests (section 3.4).
- [ ] One real session of 24 h on the lab host has each new event or its `reader_state`. The report gives counts only, no raw lines.
- [ ] A follow-up task names the first reader (findings for scenarios 1 to 6 of the old plan).

## How to check

The boxes above. The code checks are in the three step tasks.
Files you own: `tasks/0230-*.md`, the follow-up task file.

## Dropped

The steps are 0670, 0671 and 0672; the 24 h proof is 0755 (owner 2026-12-23).
