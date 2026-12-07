---
id: 0380
title: "Pack ask rules read the same network incident list that the ask counts"
status: todo
priority: p2
size: s
depends: 0176
branch:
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

- [ ] `RuleFacts` incident counts come from the same `network_incidents` list.
- [ ] A reconciled-session row in the 0176 table (`an_ask_counts_the_incidents_of_the_times_it_quotes`).
- [ ] The dead `facts` field and its setter in `lib.rs` are deleted.

## How to check

`ak check fast`; full CI; local golden check (no golden change).

## Follow-ups
- Quality review nit f6: `crates/lw-core/src/classify/loss_window.rs` `degraded()` collects a `Vec`
  per tick per path; iterate `counted()` instead.
- Quality review nit f7: `src/web/ui/src/support.ts` disabled export links keep `href="#"`;
  remove the attribute while disabled.
