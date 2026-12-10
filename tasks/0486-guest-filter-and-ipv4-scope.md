---
id: 0486
title: "Release arch review 16 must: guest event filter fails closed; one IPv4 scope rule"
status: done
priority: p1
size: s
depends: 0462
branch: t3/w99-0486
---

## Why

Release architecture review 16 (2026-12-10, range adb33e49..754d2350, 7/10). The guest event
filter `owner_only` (`crates/lw-web/src/api/guest_view.rs:11-16`) is a deny-list that ends in
`_ => false`: a new event kind goes to guests in full. Now `DhcpLease` gives guests the DHCP
server and DNS addresses (`crates/lw-sense/src/lease.rs:98`), which name the ISP like the hidden
trace hops. Four places decide "public or private IPv4" with four different lists, so ntfy
redaction prints addresses the trace calls not global. Kind: privacy. Model: Opus.

## Done when

- [x] The guest filter matches every `EventKind` with no `_` arm (a new kind does not compile until it is decided).
- [x] Guests get `DhcpLease` without `lease.server`, `lease.dns` and `prev_server` addresses; one test row fails on master.
- [x] One `Ipv4Scope` function in lw-model; `lw-notify/src/redact.rs:132`, `lw-sense/src/probe/trace_class.rs:36-58`, `lw-store/src/evidence/redact.rs:308-317`, `lw-sense/src/lease.rs:87-93` call it; a table test covers multicast, 198.18/15, 240/4, 0/8, 192.0.0/24, broadcast and the documentation ranges.

- [x] Quality review should 4 (decision, coordinator, owner may revert: alias, per ADR 0018 "a MAC becomes a role"): an interface name made from a MAC (`wlx<12 hex>`, `enx<12 hex>`) gets an alias in bundles (`crates/lw-store/src/evidence/redact.rs:177` and other `iface` fields), pack rows and push titles; reuse the lw-sense name-form check. Test row fails on master. (pack rows -> task 0490)

- [x] 0462 r1 f6: IPv6 address fields of samples and `link_change` are hidden from guests by one rule that fails closed (one struct cleared as a whole, or a test that serializes a guest `/api/status` with every `Ipv6Addr` field set and finds no address).

- [x] Review r1 (2026-12-10) f1-f7: the cut aggregates hold the alias; the layer per path and the
  pack match join a MAC-form path by alias, a crash entry keeps the stored names; a guest gets no
  ISP hop, SSID, BSSID, router model or DNS server (`/api/status`, `/api/scan`, `/api/live`,
  events); a lease role `reserved`; one MAC-form rule in lw-sense; the lease test literal.

- [x] Review r2 (2026-12-10) f1, f2, f3, f5: `/api/status` gives a guest `session.network` without
  the gateway address and MAC, BSSIDs and ISP hop; roam, reconnect, Wi-Fi disconnect and
  `network_info` events have no BSSID or gateway for a guest; a bundle names a DNS server that is
  neither global nor of a LAN `reserved` (the lease role rule); a guest scan shows no empty label
  or BSSID cell. Review r3 f1: a guest gets a `note` event with no text and a `security` event
  with no detail (they named the ISP hop, the gateway, MACs, servers, an SSID). Task 0491: other
  routes (`/api/report`, `/api/sessions/{id}/summary`, `/api/support-report`, `/api/compare`,
  evidence routes, `/api/router/audit`), r2 f4, and the free text of `HostAlert.detail` and
  `TaskRestart.error` (a guest still gets it as stored). This task covers only the routes named
  here.

## Decisions (coordinator, owner may revert)

- r1 f4: strip now. A guest gets no Wi-Fi `ssid`/`bssid`, scan SSIDs/BSSIDs, router `model` or
  `sample.dns.server`.
- r1 f5: a new lease role `reserved` (no address stored) for an address that is neither global
  nor of a LAN.
- r1 f8: dropped (the guest copy and compare per envelope stays).
- r2 f1, f2: strip now (as r1 f4). A guest gets no `gateway_ip`, `gateway_mac`, `bssids`,
  `isp_hop` of the network fingerprint (the `subnet` stays) and no BSSID of a roam, reconnect or
  Wi-Fi disconnect event.

## How to check

`ak check fast`; full CI (`FULL=1 ak ci remote`).
