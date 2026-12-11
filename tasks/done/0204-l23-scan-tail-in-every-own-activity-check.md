---
id: 0204
title: L23: the scan tail applies to every own-activity check; no classify to analyze cycle (review 4)
status: done
priority: p1
size: m
depends: 
branch: t3/task-0204-wifi-scan-tail-own-activity
---

## Why

Opus review 4. Spot-checked: `classify/scan_tail.rs:5` imports `analyze::limits`; `ingest.rs:25`,
`reclassify.rs:86` and `run/tick/hop.rs:70` use `scan_active` without the tail.

1. Move `SCAN_TAIL_HOLD_S` and its assert to `classify/limits.rs`; fix the references.
2. The DNS memory (`reclassify.rs:86`, `run/tick/hop.rs:70`) and `record_stall` (`ingest.rs:25`) use
   the tail too. Compute own activity in one place (for example in `DnsMemory::record`). Failing
   inputs: scan ticks 100..105; a DNS query lost at 107 and one at 117 gives `DnsDown`; tick 106 with
   gateway RTT 900 ms and state `Ok` counts as a network stall.
3. The analyzer keeps `IfAcc::scan_tail` across runs (`accs.rs:93`); the classifier resets per run.
   Reset it when `run` changes.
4. Tail ticks get the allowance twice (`attribution/candidates.rs:37`: they count as scan ticks and
   `SCAN_BASE_S` is added): a real 5 s drop at 106..110 on Wi-Fi with Ethernet OK becomes
   `ObserverConfirmed`. Do not add the base to tail ticks.
5. `engine.rs` `Analyzer::sample` is over 80 lines: extract one block (0189 item 1).

Model: Opus. Kind: behaviour change (explain each golden diff entry).

## Done when

- [x] A table row per item 2, 3, 4 that fails on master. Live, analyze and `--reclassify` agree.
- [x] No import of `crate::analyze` under `classify/`.

## How to check

`TARGET_VOLUME=lw-target-0204 scripts/ci.sh --docker`.
Files you own: `crates/lw-core/src/**`, `src/run/**`, `testdata/golden/**`, `docs/**`, `CHANGELOG.md`, `tasks/done/0204-*.md`, `tasks/done/0189-*.md`.
