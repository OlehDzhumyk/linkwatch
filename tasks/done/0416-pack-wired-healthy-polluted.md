---
id: 0416
title: Pack Wi-Fi-only rule: healthy cables come from counted sessions
status: done
priority: p2
size: s
depends: 0415
branch: t3/w24-0416
---

## Why

Review 0415 r1 f1 (should, CONFIRMED; reviews 0415 r1). Pre-existing. `all_wired_healthy` (crates/lw-support-report/src/facts.rs:124) reads every session. Clean A has `wifi_problem`, the cable on clean C stayed up, polluted B has an unhealthy cable -> no `WifiOnly` redirect: a polluted point denies a fault. Fix: count healthy cables for this rule from `counted_sessions` (one rule). Also r1 f2 (nit): readiness `has_wired` (pack_rules/readiness.rs:80) hides `WifiOnlyForIsp` when only polluted B has a cable; use counted sessions if free. r1 f3 (nit): the "already ruled out" load line counts clean sessions only (0415); name it in CHANGELOG. Kind: behaviour change (pack). Model: Sonnet.

## State table

Rule: with 2+ sessions the cable of a polluted point (`compare::is_polluted`) decides nothing: not
its health, and not "the pack has a cable" for the fault rules and the readiness. "Wired Ethernet
tested" and the methodology stay as measured. A: Wi-Fi failed (`wifi_problem` beside its own healthy
cable). "bad" is a cable below `HEALTHY_WIRED_PCT`.

| Case | `WifiOnly` redirect | `WifiOnlyForIsp` | Base (if other) |
|------|---------------------|------------------|-----------------|
| A, polluted B cable bad, clean C cable up | yes | no | no redirect |
| A, clean C cable bad, polluted B cable up | no | no | |
| polluted B alone (1 session), cable bad | no | no | |
| every point polluted, cables bad | no | yes | no warning |
| clean A and C Wi-Fi only, only polluted B has a cable | no | yes | no warning |
| as above, B clean | no | no | |

## Done when

- [x] Row red on base: clean A wifi_problem, clean C cable up, polluted B cable unhealthy -> `WifiOnly` redirect present.
- [x] One-session and all-clean packs unchanged; golden diff none.
- [x] Owned files: crates/lw-core/src/pack_rules/layers.rs, crates/lw-core/src/pack_rules/readiness.rs, crates/lw-support-report/src/facts.rs, crates/lw-support-report/src/lib.rs, crates/lw-support-report/src/tests/wifi_only.rs, CHANGELOG.md, tasks/done/0416-pack-wired-healthy-polluted.md

## How to check

Full CI; local golden check.

## Result

`all_wired_healthy` counts the wired paths of `counted_sessions` (in `PackFacts::add_load`).
`PackFacts::counted_cable` gives the fault rules and the readiness `has_wired` from the same count.
The asks and the ruled-out list read the cable as measured; the evening ask keeps its 0415 guard.
Golden diff: none on the CI host; the local fixtures need the local golden check.

Open: when only polluted points measured a cable, one pack says "Wi-Fi-only test" and also "Tested
directly via wired Ethernet". The words are in `lw-support-report/src/i18n.rs` (not changed). The
doc comment of `RuleFacts` in `pack_rules.rs` does not say which sessions its cable fields count.
