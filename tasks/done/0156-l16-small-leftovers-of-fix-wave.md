---
id: 0156
title: L16: leftovers of the fix wave 0153-0155
status: dropped
priority: p3
size: s
depends:
branch:
---

## Why

Items the agents of 0153-0155 named and left (none changes a verdict on normal input).

1. Redaction: `Authorization= Basic x` (space after `=`) is not masked (`support_report/redact/paths.rs`). (Done in task 0171: the matrix row fails on the old code, 760f08b.)
2. Done in task 0163 (branch `t3/isp-hop-rule-reclassifier`): `analyze::hop::HopKnown` answers per
   run, and each episode keeps its run (`EpFlags::run`). Test:
   `a_run_that_overlaps_an_earlier_run_in_time_keeps_its_own_hop_answer`.
3. `docs/adr/0008-deterministic-gates.md` still describes the upward-import ast-grep rules that W3 removed. (Done in task 0164, branch t3/remove-core-no-tokio-rule: ADR 0008 item 1 rewritten.)
4. `tools/size-baseline.json` keeps `crates/lw-run/src/tick.rs::tick_loop` at 140; it is 138. Run `update`.

## Done when

- [x] A test row for item 1 fails without the fix (task 0171).
- [x] An engine test with two runs that overlap in time gives the per-run answer (task 0163).
- [ ] ADR 0008 matches the gates. The baseline matches.

## How to check

`TARGET_VOLUME=lw-target-0156 scripts/ci.sh --docker` passes. No golden change.

## Dropped

Open box already true: docs/adr/0008-deterministic-gates.md:24-25 states the gates, and tools/size-baseline.json has no tick_loop entry.
