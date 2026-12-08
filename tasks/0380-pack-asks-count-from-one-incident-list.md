---
id: 0380
title: "Pack ask rules read the same network incident list that the ask counts"
status: done
priority: p2
size: s
depends: 0176
branch: t3/w12-pack-on-base
---

## Why

Quality review before v0.14.0 (2026-12-07, Opus), after the release candidate:
- f3 should PLAUSIBLE: `crates/lw-core/src/analyze/engine.rs:116` vs `:143`. `incidents::merge` counts
  before `cap_polluted`; asks count from final `report.episodes`, but the rules that decide whether
  an ask applies read `report.incidents`. Equal today; one source is the aim of A9.
- f4 should PLAUSIBLE: `crates/lw-core/src/compare/one_path.rs:53-56` `reconcile` assumes one
  one-path episode = one incident; `AskTimes` regroups by overlap.
- f5 nit CONFIRMED: `crates/lw-support-report/src/asks.rs` keeps `#[expect(dead_code)] facts`
  "until w8-ui removes it"; w8-ui is merged.

Arch review 11 (2026-12-07) agrees: f4/S2 (asks apply from report counts, text from `AskEvidence`;
A9 half met) and f5/S1 (dead `facts`). S2: delete the per-layer incident counts in `PackFacts` and
`RuleFacts` (`facts.rs:31-35`, `:176-180`, `pack_rules.rs:51-69`); `asks.rs:98`, `:109`, `faults.rs:41`
read `AskTimes` / `AskEvidence::incidents`.

## Done when

- [x] `RuleFacts` incident counts come from the same `network_incidents` list.
- [x] A reconciled-session row in the 0176 table (`an_ask_counts_the_incidents_of_the_times_it_quotes`).
- [x] The dead `facts` field and its setter in `lib.rs` are deleted.

Done (stack w12-pack, 2026-12-08): `pack_rules::LayerIncidents` replaces the per-layer counts in
`RuleFacts` and `PackFacts`. Not a pure refactor: on the base, a one-path episode over two line
outages, corrected by a cable session, gave no provider ask and a Wi-Fi-only redirect (red test
`an_ask_applies_and_counts_from_the_incidents_it_quotes_after_a_reconcile`). No golden change.

## How to check

`ak check fast`; full CI; local golden check (no golden change).

## Follow-ups
- Quality review nit f6: `crates/lw-core/src/classify/loss_window.rs` `degraded()` collects a `Vec`
  per tick per path; iterate `counted()` instead.
- Quality review nit f7: `src/web/ui/src/support.ts` disabled export links keep `href="#"`;
  remove the attribute while disabled.
- `compare::one_path::reconcile` still moves `report.incidents` one count per episode. No pack rule
  reads that map now. Delete the move and its asserts in `crates/lw-core/src/compare_tests.rs`
  (not owned by this task).
- Review round 1: add a dedicated test for an episode that is polluted and capped after
  `incidents::merge`. The pack rules read the final episodes; no test holds this case.
