---
id: 0131
title: L6: support-report thresholds duplicated with core (-75 dBm, 150 ms, retry >=60 vs >60)
status: done
priority: p2
size: s
depends: 0125
branch: t3/implement-task-0293
---

## Why

A rule must live in one place (AGENTS.md). The support report copies thresholds and `>=60` differs from `>60`.

## Done when

- [x] The shared thresholds live once in `lw_core::limits` (weak signal, retry rate); the support pack and the advisor of `lw-router` call its predicates.
- [x] The pack-only thresholds (-67 dBm degraded band, 150 ms loaded RTT, bufferbloat ratio) are named constants with reasons in `crates/lw-support-report/src/pack_limits.rs`.
- [x] The retry comparison is the same everywhere; golden diff explained if any.

## How to check

`TARGET_VOLUME=lw-target-<task> scripts/ci.sh --docker` passes. Explain any golden diff entry by entry (ADR 0003).

## Follow-ups

- The web UI keeps its own copy of the -67 dBm "good" signal band (`src/web/ui/src/status.ts`, `sigTone`, and the `tip.signal.norm` text); the pack's copy is `DEGRADED_SIGNAL_DBM` in `crates/lw-support-report/src/pack_limits.rs`. No task yet.
