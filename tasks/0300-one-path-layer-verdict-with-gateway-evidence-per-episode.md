---
id: 0300
title: "One Wi-Fi path names the failed layer: gateway evidence per episode (replaces 0283 and 0284)"
status: done
priority: p1
size: m
depends:
branch: t3/implement-brief-0300-on-base
---

## Why

Audit F1 and F2 (docs/audit/collector-analyzer-2026-12.md). Owner rule: Wi-Fi only is first class;
the network is never blamed falsely. Tasks 0283 and 0284 were tried on 2026-12-06 (branch
`t3/implement-task-0283`, kept for reading, not merged) and stopped after two review rounds.

Why it failed: a tick state is not proof for a whole episode. `IspDown` and `WanDown` do not prove a
gateway reply when the gateway never answers ICMP (`gw_seen` false), when the run starts inside an
outage, or when the episode is mixed (`dominant_state` takes a nearer state at 25 percent of the bad
ticks: 80 percent `WanDown` + 20 percent `LanDown` gave a line verdict at -78 dBm). `DnsDown` has
the same mixed-episode gap. The state per tick cannot prove it; the episode needs its own evidence.

Requirements found by the four reviewers (Opus twice, second family once, Opus re-check):
1. The episode carries a count of bad ticks where the gateway answered in the same tick (from the
   samples, `ingest`/`episodes`/`engine`). A layer is named only when every bad tick (or a named
   share, constant with a reason) shows it; else `single_path` and the radio blind stays.
2. One rule for live (`classify`) and analyzer (`cross_path`).
3. "One path" is decided by the paths that took part in the incident (`is_comparable`), not by the
   configured interface count: an unplugged cable is no second path.
4. Pack: an episode that one of two concurrent paths saw is not "all paths". A one-path `Dns`
   episode beside a clean concurrent session on the same network must not become a Wi-Fi fault
   (DnsDown proves the radio carried traffic). Same network means `Same` or `Likely`, not
   `Unknown`. Do not put a rule in a surface crate: use `lw-core::compare`.
5. Headline text for one path ends with "the router itself is not excluded" (EN, natural UK).
   The live alert has the caveat too. One text in Rust and in `locale_en.ts`.
6. 0284 follows from 1: weak or busy radio blinds nothing for a layer the episode proves; `Router`
   may stay blinded.
7. Leftovers: task 0299 (`is_no_link` window, `tally()` order, `now.ts`).
Model: Opus. Kind: behaviour change. Second-family review (verdict logic, every surface).

## Done when

- [x] A synthetic row per requirement 1: gateway never answers; run starts in an outage; mixed episode 80/20; clean episode. Each fails on Base where behaviour changes.
- [x] ADR 0010 records the decision and the evidence rule.
- [x] Surfaces: headline, Markdown, pack EN/UK, advice, alert, UI locales, `dist`, ts-rs; CHANGELOG.
- [x] Each golden diff entry explained.
- [x] Owned files: crates/lw-core/**, crates/lw-model/src/**, crates/lw-router/src/advice.rs, crates/lw-notify/src/**, crates/lw-support-report/src/**, crates/lw-run/src/tick.rs, crates/lw-run/src/tick/**, src/web/ui/src/**, src/web/ui/dist/**, testdata/golden/**, docs/adr/**, docs/CONTRACTS.md, docs/ARCHITECTURE.md, tools/size-baseline.json, CHANGELOG.md, tasks/0300-*.md

## How to check

`TARGET_VOLUME=lw-target-0300 sh scripts/verify-changed.sh`, then full CI.
