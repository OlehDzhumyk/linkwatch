---
id: 0284
title: W2: weak or busy Wi-Fi does not blind an incident that the gateway proves is beyond the radio
status: done
priority: p1
size: s
depends: 0283
branch: t3/implement-task-0283
---

> Superseded 2026-12-06 by task 0300 (merged, CI green at 1704908), which uses gateway evidence per episode instead of the tick state. The boxes below describe the rejected design; they stay open on purpose. Do not start this task.

> Blocked 2026-12-06: tried on branch `t3/implement-task-0283` (not merged); two review rounds found false network blame (a tick state does not prove a gateway reply for the whole episode). Replaced by task 0300.

## Why

Audit [docs/audit/collector-analyzer-2026-12.md](../../docs/audit/collector-analyzer-2026-12.md), F2.

`crates/lw-core/src/analyze/attribution/blinding.rs:30-63`: on one Wi-Fi path with no independent
evidence, busy ≥ `BUSY_CHANNEL_PCT` (70 %) or signal ≤ `WEAK_SIGNAL_DBM` (−75 dBm) blinds `Router`
and `Line` and turns a `Network` finding into `Inconclusive`. The episode state is not read.

For `IspDown`, `WanDown` and `DnsDown` the gateway answered through the same radio in the same
ticks, so the radio did not cause the outage. Blinding `Line` there throws away the one answer a
Wi-Fi-only user can get. The rule stays right for `LanDown` and `Degraded`.

Depends on 0283 (same headline and golden files; one branch is fine).

Model: Sonnet. Kind: behaviour change.

## Synthetic reproduction

One path `wlo1`, signal −78 dBm, busy 40 %. Gateway 192.0.2.1 answers every tick; ISP hop
198.51.100.1 answers; 203.0.113.10 fails for 300 s (`WanDown`). Today: `inconclusive`, low, blind
`weak_signal` on `Line`, flip "A second path (for example Ethernet) …". Wanted: `network`, no blind
on `Line`; `Router` may stay blinded. Negative row: the same signal with `LanDown` stays
`inconclusive`.

## Done when

- [x] Dropped by the owner 2026-12-09 (D7); the items below are not done.
- (not done) `apply_masking` reads the episode state (via `IncidentFacts`): a state that needs a gateway reply does not blind `Line`.
- (not done) Rows in the blinding table: `WanDown` and `IspDown` at −78 dBm (fail on master), `LanDown` at −78 dBm (unchanged).
- (not done) Every surface that shows `blinded` and the flip text is checked; locales unchanged or updated in EN and UK; CHANGELOG.
- (not done) Each golden diff entry is explained.
- (not done) Owned files: crates/lw-core/src/analyze/attribution/**, crates/lw-core/src/analyze/stages/facts.rs, testdata/golden/**, CHANGELOG.md, tasks/done/0284-*.md

## How to check

`TARGET_VOLUME=lw-target-0284 sh scripts/verify-changed.sh`, then full CI.

## Outcome

Dropped by the owner 2026-12-09 (questionnaire D7): not done, no work. The analyzer is frozen.
