---
id: 0416
title: Pack Wi-Fi-only rule: healthy cables come from counted sessions
status: doing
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

- [ ] Row red on base: clean A wifi_problem, clean C cable up, polluted B cable unhealthy -> `WifiOnly` redirect present.
- [ ] One-session and all-clean packs unchanged; golden diff none.
- [ ] Owned files: 

## How to check

Full CI; local golden check.

