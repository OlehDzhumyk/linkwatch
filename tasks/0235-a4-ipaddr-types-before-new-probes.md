---
id: 0235
title: A4: `IpAddr` instead of `Ipv4Addr` in the model and the probes (types only, no IPv6 probes) before new probe work
status: doing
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

- [ ] No `Ipv4Addr` in public types of `lw-model`, `lw-config` and the probe API (`grep` shown; internal IPv4-only code may keep it with a reason).
- [ ] Old recorded sessions load unchanged (golden tests); full CI passes; no golden change.

## How to check

`TARGET_VOLUME=lw-target-0235 scripts/ci.sh --docker`.
Files you own: `crates/lw-model/src/**`, `crates/lw-config/src/**`, `crates/lw-sense/src/**`, `crates/lw-run/src/**` (call sites only), `tasks/0235-*.md`.
