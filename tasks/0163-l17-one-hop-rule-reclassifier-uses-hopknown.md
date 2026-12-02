---
id: 0163
title: L17: one per-run ISP hop rule in the core (review: delete isp_known; hop address reaches the analyzer)
status: done
priority: p2
size: m
depends: 
branch: t3/isp-hop-rule-reclassifier
---

## Why

Opus review 2026-12-02. (1) Subtraction: `crates/lw-core/src/analyze/reclassify.rs:41,72-75` keeps
an `isp_known` flag; `cross_path::HopKnown` (`feed`, `at`) holds the same rule: one rule is written
twice in the core. (2) Should fix, CONFIRMED: the live loop (`src/run/tick/hop.rs:38`) resets "hop
known" when discovery finds a new hop address; `HopKnown` and `Reclassifier` reset only per run.
Input: one run, hop A answers, discovery sets hop B, both paths `wan_down` before B answers: live
gives `upstream_problem`, the analyzer gives `internet_problem`. The comment "the three agree on one
session" (`cross_path.rs:77`, `hop.rs`) is false. Fix by feeding the `isp hop X (was Y)` note
(`background.rs:107`) into `HopKnown` and `Reclassifier`, or by recording the hop address in the
sample. (3) `src/run/tick/hop.rs:133`: the test
`the_hop_memory_survives_a_restarted_tick_loop_in_the_same_run` cannot fail for the defect it
names (own `RwLock`, calls `merge`): drive `Ctx` and restart the loop, or rename it.
Overlaps task 0156 item 2 (`HopKnown` by time, backward clock step): do both in one place.
Model: Opus. Kind: behaviour change, golden diff explained per entry. A new field in a stored
sample or session format needs a spec and the owner's yes first (HANDOFF "Needs owner").

## Done when

- [x] `Reclassifier` uses `HopKnown`; the `isp_known` flag is gone (deleted lines counted in the report).
- [x] The A, B input above gives the same answer live and in the analyzer; the test fails on the old code.
- [x] The restart test fails when `isp_hop` moves back into `tick_loop`.
- [x] Wrong comments fixed. Full CI passes.

## How to check

`TARGET_VOLUME=lw-target-0163 scripts/ci.sh --docker` passes.
