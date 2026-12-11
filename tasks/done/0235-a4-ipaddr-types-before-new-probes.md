---
id: 0235
title: A4: `IpAddr` instead of `Ipv4Addr` in the model and the probes (types only, no IPv6 probes) before new probe work
status: done
priority: p2
size: m
depends: 0217
branch: t3/w20-0235
---

## Why

Architecture note 2026-12-03: `Ipv4Addr` is in `crates/lw-model/src/net.rs` and in every probe of
`crates/lw-sense`. Each new probe (0224 DNS per resolver, 0226 path trace and Path MTU, 0228 IPv6)
raises the cost of the type change (ARCHITECTURE R10). Do the type change first, alone: the model,
config and probes take `IpAddr`; behaviour stays IPv4. Stored samples keep loading (serde accepts
the same strings).

Model: Sonnet. Kind: refactor; no behaviour or golden change.

ADR 0012 rule 2: stored IPv4 fields (`link.ipv4`, `link.gateway`, `ProbeResult.server`, `NetworkFingerprint.gateway_ip`, `isp_hop`) keep `Ipv4Addr`; change only types that are not stored.

## Done when

- [x] No `Ipv4Addr` in public types of `lw-model`, `lw-config` and the probe API (`grep` shown; internal IPv4-only code may keep it with a reason).
- [x] Old recorded sessions load unchanged (golden tests); full CI passes; no golden change.

## How to check

`TARGET_VOLUME=lw-target-0235 scripts/ci.sh --docker`.
Files you own: `crates/lw-model/src/**`, `crates/lw-config/src/**`, `crates/lw-sense/src/**`, `crates/lw-run/src/**` (call sites only), `tasks/done/0235-*.md`.

## Result (2026-12-08)

`targets.gateway`, `isp_hop`, `internet` and `dns_servers` are `IpAddr`; the config check refuses
an IPv6 address in them (before: a parse error). `targets.tcp` is not changed (`SocketAddr`; it
took IPv6 before). `ping`, `query_with_answers` and `discover_isp_hop` take `IpAddr`; IPv6 gives
`ipv6_unsupported` (`discover_isp_hop`: `None` and a warning) and opens no socket. `probe_ttl` is
not public now. `subnet_cidr` takes `IpAddr`.

**Blocked:** `src/cli/wire/tests.rs` lines 69 and 71 are not in the file list. Both need `.into()`
after `Ipv4Addr::LOCALHOST`; without it the tests of the root crate do not compile.

### `grep -rn Ipv4Addr crates src --include='*.rs'`: the kept uses

Public types of `lw-model`, `lw-config`, probe API:

| Where | Use | Reason |
|---|---|---|
| `crates/lw-model/src/model.rs` | `NetworkFingerprint.gateway_ip`, `isp_hop`; `LinkState.ipv4`, `gateway` | stored; ADR 0012 rule 2 |
| `crates/lw-model/src/model/probe.rs` | `ProbeResult.server`, `from_server` (writes it) | stored; ADR 0012 rule 2 |
| `crates/lw-model/src/net.rs` | `as_v4` result | the one conversion to the stored IPv4 fields |
| `crates/lw-config/src` | `compat_tests.rs` only | test values |
| `crates/lw-sense/src/probe` | private and `pub(crate)` code, tests | `AF_INET` sockets, `IP_RECVERR`, A records, the ISP hop walk |

Other public items of `lw-sense` (not the probe API):

| Where | Reason |
|---|---|
| `resolvers.rs`: results of `for_paths`, `server_of_round`, `resolv_conf_servers` | the values of `ProbeResult.server` (ADR 0012, task 0224 note) |
| `link.rs`: `in_subnet`, `parse_arp_table`, `arp_mac`, `parse_systemd_lease_server`, `dhcp_server` | IPv4 protocols: ARP, DHCPv4, the IPv4 route table |
| `lan.rs`: `hosts`, `sweep`, `neighbours`, `count` | a sweep of an IPv4 subnet and ARP; an IPv6 subnet cannot be swept |

Code that holds or reads IPv4 values only:

| Where | Reason |
|---|---|
| `crates/lw-run/src` | gateway and ISP hop go to stored fields; DNS server goes to `ProbeResult.server`; LAN sweep |
| `crates/lw-check/src` | gateway from `link.gateway`; `IfaceBaseline.gateway` is stored in `calibration.json` |
| `crates/lw-core/src/analyze` | DNS counts keyed by `ProbeResult.server`; `change_note` writes the stored ISP hop |
| `crates/lw-session/src/acc.rs`, `crates/lw-live/src/lib.rs`, `crates/lw-web/src/api` | copies of stored IPv4 values (gateway, ISP hop) |
| `crates/lw-web/src/lib.rs` | host header check: is this text an IPv4 literal |
| `crates/lw-router/src` | UPnP, SNMP and HTTP to an IPv4 gateway (frozen extension) |
| `crates/lw-security/src/lib.rs` | ARP and DHCPv4 gateway checks, A-record answers |
| tests in `lw-core`, `lw-run`, `lw-session`, `lw-store`, `lw-support-report`, `src/cli/wire` | test values |

