---
id: 0848
title: "Rests of the packet counters: units, size on other systems, tests"
status: doing
priority: p1
size: s
depends: 0683
branch: t3/task-0848
---

## Why

Review of 0683, round 1 (`reviews/*-0683-*-r1.md`, f1 to f10). No stored value is false. But a later analysis can calculate a wrong share, and a system that is not Linux writes many useless names.

## Done when

- [ ] f2: the comments, the binding and `docs/CONTRACTS.md` say that `tcp_in_segs` counts packets after GRO joined them and `tcp_out_segs` counts segments: a share of the two is not a loss.
- [ ] f3: a system without these files does not write all names in each `not_seen` (about 6.6 MB for one day). One line for a run says it, and a reader can still tell "not built" from "not read".
- [ ] f1: a test fails when the result of one of the six new readers does not reach `reader_state`.
- [ ] f4: a test fails when the cause of a failed read is lost (permission against no source).
- [ ] f5 to f8: the texts are exact; `sockstat6`, `nf_conntrack_max` and one absent TCP setting have a cause, or the text says that they have none.
- [ ] f9, f10: tests for the state `off`, querier V1 and `htcp`.

## How to check

Each test is red with its mutation from the review. No golden file changes; an old session reads.

Files you own: `crates/lw-sense/src/run_counters.rs`, `crates/lw-sense/src/run_counters/**`, `crates/lw-run/src/counters_task.rs`, `crates/lw-run/src/reader_state.rs`, `crates/lw-model/src/model/**`, `src/web/ui/src/api/**`, `testdata/compat/**`, `docs/CONTRACTS.md`, `docs/LIMITS.md`, `CHANGELOG.md`, `tasks/0848-*.md`
