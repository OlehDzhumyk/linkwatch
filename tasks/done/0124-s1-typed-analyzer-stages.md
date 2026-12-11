---
id: 0124
title: S1: typed analyzer stages replace the 40-field IfAcc
status: done
priority: p1
size: l
depends: 0115
branch: t3/target-architecture-one-pass
---

## Why

The analyzer keeps its state in one struct with about 40 fields. A change in one stage can break another (ARCHITECTURE.md, P3).

Added 2026-12-03 (owner: finish the architecture before more bug fixes). Reviews 3-5 found defects
that came from state kept twice; S1 takes these in the same pass (from task 0212, items 1-3): one
`ScanTail` per path (`DnsMemory` takes `OwnActivity`), one `OwnTicks` struct instead of the counters
copied through `OpenEp`, `EpFlags` and `IncidentFacts`, delete `OwnActivity::scan_or_tail`. No golden
change: S1 is a refactor. Bug fixes 0208 and 0209 come after S1, on the new stages.

Done in task 0213 (commits S1a to S1d). The stage `attribute` is `stages/facts.rs`; `ingest` is
`analyze/ingest.rs`.

## Done when

- [x] Stages are typed functions: ingest, episodes, cross_path, attribute, iface_report.
- [x] `cause` is a `Verdict`, not an `Option`.
- [x] `Finding` has no `Default`.
- [x] No golden file changes (pure refactor); each stage has unit tests.

## How to check

`TARGET_VOLUME=lw-target-<task> scripts/ci.sh --docker` passes. `git diff` shows no golden file change.
