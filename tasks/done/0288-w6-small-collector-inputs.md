---
id: 0288
title: W6: small collector inputs: self-traffic over the real interval, counter read errors, per-link DNS, operstate unknown
status: done
priority: p3
size: s
depends:
branch: t3/implement-task-0288
---

## Why

Audit [docs/audit/collector-analyzer-2026-12.md](../../docs/audit/collector-analyzer-2026-12.md), F6–F8.
All PLAUSIBLE; each is small. Do them one commit each.

1. `crates/lw-core/src/analyze/ingest.rs:273-276`: the self-traffic rate divides the byte delta by
   `opts.tick_s`. After a skipped tick the delta covers 2 s, so the rate doubles. Use the real
   interval between the two samples.
2. `crates/lw-sense/src/link.rs`: `read_u64` returns 0 on a read error. The next good read then
   gives a delta of the whole counter (one tick of false "own traffic"). Return `None` and skip the
   delta for that tick.
3. `crates/lw-run/src/tick.rs:281`: without configured DNS servers, every path probes the servers
   of the global resolv.conf. With a VPN or per-link resolvers a path probes a server it cannot
   reach → false `DnsDown`. Use the per-link servers when systemd-resolved gives them, else the
   gateway, else the global list (document the order).
4. `crates/lw-sense/src/link.rs:24-28`: `up` needs `operstate == "up"`. A driver that reports
   `unknown` while it passes traffic gives `LinkDown` for the whole session. Treat `unknown` with
   `IFF_UP`, `IFF_RUNNING` and carrier as up (the kernel documents `unknown` for drivers that do
   not set operstate).

Model: Sonnet or Haiku. Kind: behaviour change (small).

## Synthetic reproduction

1. Samples at t=0 s and t=2 s (one tick skipped), delta 2.6 MB: rate 10.4 Mbit/s today (own load at
   10 Mbit/s); real 5.2 Mbit/s.
2. rx_bytes read 0 (error) at t=1 s, 5 000 000 000 at t=2 s: delta 5 GB today.
3. resolv.conf lists 198.51.100.53 (reachable only through a VPN); `wlo1` without the VPN
   probes it → `DnsDown`. Per-link server 192.0.2.1 answers.
4. sysfs fixture: flags `0x1043`, operstate `unknown`, carrier 1 → `up` false today.

## Done when

- [x] One test per item, each fails on master; extend the existing tables.
- [x] Golden files unchanged, or each diff entry is explained; CHANGELOG.
- [x] Owned files: crates/lw-core/src/analyze/ingest.rs, crates/lw-sense/src/link.rs, crates/lw-run/src/tick.rs, testdata/golden/**, CHANGELOG.md, tasks/done/0288-*.md

## How to check

`TARGET_VOLUME=lw-target-0288 sh scripts/verify-changed.sh`.

## Result

- Item 4 does not ask `IFF_RUNNING`: sysfs `flags` holds `0x1003` on a running interface (checked
  in a container). Carrier and `IFF_UP` decide when `operstate` is `unknown`.
- Item 3 order: configured, per-link, global. No gateway fallback, unlike "Why" 3: with an empty
  global list `master` sent no DNS probe, and a gateway without a DNS listener would give a new
  false `DnsDown`.
- Item 3 known limit: without readable per-link files, a VPN-only global server still gives
  `DnsDown` (as on `master`). Not checked on a real host: which per-link files the service user
  can read.
- Item 1: a gap above 10 s between two samples counts as the nominal tick (clock step, suspend).
- Golden files unchanged.
