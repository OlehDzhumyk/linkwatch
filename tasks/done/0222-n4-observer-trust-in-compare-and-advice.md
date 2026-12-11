---
id: 0222
title: N4: compare and advice use Observer Trust (M15)
status: done
priority: p2
size: s
depends: 
branch: t3/w16-0222
---

## Why

Plan: [docs/DIAGNOSTICS-METHODS.md](../../docs/DIAGNOSTICS-METHODS.md), layer "analysis methods".
Ids: FS = FAILURE-SCENARIOS, IA = INCIDENT-ATTRIBUTION §7 and §10, H = HOST-ISOLATION-SCENARIOS.
`Report.observer_trust` exists (`crates/lw-core/src/analyze/stages/observer.rs`). `compare`
(`crates/lw-core/src/compare.rs`) and the advisor (`crates/lw-router/src/advice.rs`) do not read it.
IA §10 M15 ("two observers, one polluted: compare uses the clean one") is design only.

1. **Feasibility.** Possible; analysis only, no new data. Limit: sessions without host samples
   have no trust level; they keep today's behaviour.
2. **How.**
   - `compare`: each `SessionResult` carries `Report.observer_trust`. Rule M15 for each matched
     (shared) incident and each unmatched one:
     - one observer `polluted`, the other `clean` or `caution`: an incident seen only by the
       polluted observer is "not confirmed by a clean observer" and is not counted in the room
       comparison; a shared incident is confirmed by the clean one;
     - both `polluted`: the compare report has a blind "no clean observer" (element `network`) and
       makes no "room X is worse" statement;
     - `caution` is tolerated (IA §10 rule 2): no change.
     `compare::compare` is 276 lines in the size baseline: extract the trust step into a new file
     `crates/lw-core/src/compare_trust.rs` first.
   - Advice: `advice::evaluate` gets the trust level and reasons (from the live report in the web
     handler). When trust is `polluted`, the first item is "fix the monitor first" with the reasons,
     and network advice (placement, channel, ISP) drops to severity `info` with the text "after the
     monitor is fixed". If this needs a field in `crates/lw-live`, ask the coordinator (it owns that
     crate).
   - Capability: none. Cost: none on the host (report time only).
3. **Scenarios.**
   1. M15. Setup: two observers; the kitchen laptop is `polluted` (power save on, 3 % late ticks);
      the hall Pi is `clean`. 14 kitchen-only drops, 2 drops seen by both. Result: compare counts 2
      shared incidents as confirmed network incidents; the 14 are listed as "observer polluted, not
      confirmed" and do not make the kitchen "worse". Today: the kitchen has 16 incidents and looks
      worse. Surfaces: compare JSON and Markdown, the web compare view, both locales.
   2. Negative: both observers `polluted`. Result: blind "no clean observer"; no room ranking; no
      network fault is claimed from the comparison.
   3. Negative: `clean` and `caution`. Result: the same as today.
   4. Advice. Setup: live trust `polluted` because power save is on. Result: the advice list starts
      with "turn Wi-Fi power save off on the monitor"; "move the router" has severity `info`.
4. **Test plan.** Rows in `compare_tests.rs` for scenarios 1-3 (synthetic `SessionResult` values);
   advice tests for scenario 4. Fails on master: scenario 1 ranks the kitchen worse with 16
   incidents.
5. **Core** (accuracy of compare; uses an observer signal that exists). Order: fourth; it can run
   in parallel with 0219-0221 (no shared files except locales).

## Done when

Owner 2026-12-08: this task is the compare part only. The advice box is in Follow-ups.

- [x] The trust step lives in its own file (`compare/trust.rs`); `compare::compare` gets shorter, not longer.
- [x] Rows for scenarios 1-3 pass; scenario 1 fails on master.
- [x] Every surface: compare Markdown and JSON, web compare view, `locale_en.ts` and natural `locale_uk.ts`, ts-rs bindings, `dist`; IA §10 M15 marked implemented (compare part); CHANGELOG.

## How to check

`TARGET_VOLUME=lw-target-0222 scripts/ci.sh --docker`.
Files you own: `crates/lw-core/src/{compare,compare_trust,compare_tests,lib}.rs`, `crates/lw-router/src/advice.rs`, `crates/lw-web/src/api/**`, `src/web/ui/src/**`, `src/web/ui/dist/**`, `docs/INCIDENT-ATTRIBUTION.md`, `CHANGELOG.md`, `tasks/done/0222-*.md`.

## Result

- The numbers of a polluted point stay as measured; the point is marked "not ranked" (review r1 f1).
- The premise "sessions without host samples have no trust level" is false (review r1 f5): the
  analyzer gives every session a level, `clean` when nothing shows a host problem; late ticks alone
  can make it `polluted`, and M15 then applies.

## Follow-ups

- Advice, after 1.0 (owner): `advice::evaluate` in the frozen `lw-router` gets the trust level and
  reasons; when `polluted`, the first item is "fix the monitor first" and network advice drops to
  `info`; a test covers it (section 2 "Advice", scenario 4).
- Owner decision (review r1 f3): M15 says a polluted observer cannot deny either. Today a polluted
  session that stayed up still makes a clean point's incident `local_only`, and
  `compare::one_path::reconcile` (task 0391) still corrects a one-path cause from it. Decide if both
  must ignore polluted sessions.
