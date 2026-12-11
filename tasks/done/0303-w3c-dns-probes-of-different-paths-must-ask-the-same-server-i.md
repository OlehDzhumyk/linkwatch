---
id: 0303
title: W3c: DNS probes of different paths must ask the same server in the same tick
status: done
priority: p1
size: m
depends:
branch: t3/task-0303-dns-probes-same-server-on-base
---

## Why

Opus quality review of the range after review 7 (finding M1, confidence high on the code, medium on how
common). Since task 0288 each path has its own DNS server list
(`crates/lw-sense/src/resolvers.rs:15-26`, `crates/lw-run/src/tick.rs:266-271`). The verdict compares paths
in the same second (`crates/lw-core/src/classify.rs:275-283`). Two paths can ask different servers. A
server fault then looks like a Wi-Fi or wired fault. `Sample` does not record the server asked.

Synthetic case A: path `wlo1` has per-link server `192.0.2.1` (dead); path `eth0` has no per-link file and
uses the global `192.0.2.53` (works). Every DNS tick: `wlo1` `DnsDown`, `eth0` Ok; today the verdict is
`WifiProblem`. Case B: lists `wlo1=[A,B]`, `eth0=[A]`; at tick k=1 Wi-Fi asks B (dead), Ethernet asks A.

Fix shape: when `dns_servers` is not configured, give all paths one shared server per DNS tick (union of
per-link lists, else the global list). Record the server asked in a new optional `Sample` field (stored
formats change only by adding; old sessions load). A path-only DNS failure when the other path asked a
different server must not name a layer. Model: Opus (verdict accuracy). Kind: behaviour change.

## Done when

- [x] Case A and case B: all paths ask the same server in a tick (tests in `resolvers.rs` and `tick.rs`).
  Case A then gives `Dns` when the server is dead for both paths. Case B asks only the common server A,
  so B is not asked. A dead server among working ones is not reported (`DNS_FAILS_TO_COUNT`).
  Review round 1 (M1) removed the verdict rule for different servers: it fired only on stale results.
- [x] The server asked is recorded (optional field, TS bindings regenerated and committed).
- [x] CONTRACTS and CHANGELOG state the rule; no golden diff.
- [x] Owned files: crates/lw-sense/src/resolvers.rs, crates/lw-run/src/tick.rs, crates/lw-core/src/classify.rs, crates/lw-model/src/**, src/web/ui/src/api/**, docs/CONTRACTS.md, testdata/golden/**, CHANGELOG.md, tasks/done/0303-*.md

## How to check

`TARGET_VOLUME=lw-target-0303 scripts/ci.sh --docker`. Depends on 0286/0301 merged (same `tick.rs`).
