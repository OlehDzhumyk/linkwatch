---
id: 0300
title: "One Wi-Fi path names the failed layer: gateway evidence per episode (replaces 0283 and 0284)"
status: done
priority: p1
size: m
depends:
branch: t3/1-0-0300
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
- [x] Owned files: crates/lw-core/**, crates/lw-model/src/**, crates/lw-router/src/advice.rs, crates/lw-notify/src/**, crates/lw-support-report/src/**, crates/lw-run/src/tick.rs, crates/lw-run/src/tick/**, src/web/ui/src/**, src/web/ui/dist/**, testdata/golden/**, docs/adr/**, docs/CONTRACTS.md, docs/ARCHITECTURE.md, tools/size-baseline.json, CHANGELOG.md, tasks/done/0300-*.md

## How to check

`TARGET_VOLUME=lw-target-0300 sh scripts/verify-changed.sh`, then full CI.

## Review round 1 (2026-12-06, Gemini Neon; fixed by the 1.0 lead)

- R1: the live evidence counter ends an episode as the analyzer does (`classify_cfg::merge_gap_s`,
  one function for both), not at the debounced recovery; own ticks are no evidence live and
  offline. Case (a) of the review (100 `wan_down`, 3 fine, 3 `lan_down` + 3 `wan_down`) is
  inside the merge gap, so live and offline both read 103 of 106 and name the internet: one
  rule, as requirement 2 asks. Tests: `one_path_evidence.rs` (cases a, b, c).
- R2: `cross_path` passes every other path that took part to the verdict; `alone` means none.
- R3: `compare::one_path` corrects only a network-caused episode.
- R4: a cluster of DNS failures is never `LocalOnly` or `BandSpecific` (`compare/kind.rs`,
  extracted from `compare()`); the DNS pack test asserts findings and Landlord/Admin asks.
- P1: the new test uses 192.0.2.0/24 and 00:00:5e:00:53:04; the new room labels are P1/P2.
- R6: the upstream advice title says "The connection fails beyond the router" (EN, UK, dist).
- Mutation checks: each fix reverted alone makes its test fail.

## Follow-ups

- R5 (should): the web caveat compares `advice.generated_at` with `verdict_since` (race) and
  misses a cable unplugged after the verdict started; the server half needs lw-web to pass the
  live one-path fact from `LiveSnapshot` into `Basis::headline`. (fixed eef9270: task 0317, the monitor decides the caveat; the web no longer compares times.)
- R7 (nit): `incident_rows.rs` sets `stamps.one_path` from any beyond-router episode, so two
  two-path line episodes plus one one-path episode say "on the one monitored path". -> 0352.
- R8 (nit): `verdict/mod.rs` doc says "SinglePath, then Mixed, loses every tie". -> 0352 (the doc now says only `Mixed`; `SinglePath` loses first).
- Live and offline differ for ticks without link: the analyzer leaves them out of the episode,
  the live counter counts them as bad ticks without an answer. Closed by 0318 (a0f4fb9): one counter
  (`classify::OutageEvidence`) skips them on both sides.
- Round 2 (Gemini Neon, safe to merge, confidence high), should: offline evidence can rest on very
  few non-own ticks. Example: a 45 s speed test (only 30 s are explained), then 1 tick `WanDown`
  with an answer, gives evidence {1, 1}, `InternetProblem`, and unblinds a weak signal. Live stays
  `AllOk`. Fix idea: trust the evidence only with at least `debounce_ticks` non-own bad ticks.
  Closed by 0316 (a0f4fb9, `MIN_GATEWAY_EVIDENCE_TICKS`).
- Round 2, nit: 5 s scan + 3 s tail as `LanDown`, then 22 `WanDown` with an answer: live gives
  `InternetProblem`, offline counts the own ticks in `dominant_state` and gives `SinglePath` (safe side).
  Decided in 0316: a written reason in ADR 0010 rule 1, and a test.
