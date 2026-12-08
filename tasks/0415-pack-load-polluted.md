---
id: 0415
title: Pack load asks and readiness leave out a polluted session
status: doing
priority: p2
size: s
depends: 0413
branch: t3/w23-0415
---

## Why

Review 0413 r1 f1 (should, CONFIRMED; reviews 0413 r1). Pre-existing. Clean A up, polluted B with one load drop, clean C up -> headline healthy (0413), but `add_counts` (crates/lw-support-report/src/facts.rs:151) counts B's `load_incidents`, so `load_only_fault` is true: a `Bufferbloat` ask at Medium and readiness `LoadOnly`. The RTT peak and idle RTT of B also feed the bufferbloat test. The pack contradicts its headline. Fix: the load counts and RTT read through `counted_sessions` (one rule). Also r1 f3: move `counted_sessions` to a free fn next to `counted_episodes` in pack_rules (re-export). Also r1 f4 (nit, PLAUSIBLE): `has_wired` in evening.rs:48 comes from all sessions; use counted sessions if the fix is free. Kind: behaviour change (pack). Model: Sonnet.

## State table

Rule: with 2+ sessions a polluted point (`compare::is_polluted`) gives the pack no load drop (count
or quoted time) and no idle or loaded RTT, and its cable is no "a cable shows it" proof for the
evening ask. A, C: clean, Wi-Fi only, up. B, D: polluted unless said.

| Case | Bufferbloat ask / `LoadOnly` | Evening ask | Base (if other) |
|------|------------------------------|-------------|-----------------|
| A, B one load drop, C | no / no | - | Medium / yes |
| A and B one load drop each, C | Medium, A's one drop / yes | - | quotes 2 drops |
| only B has a high loaded RTT, C | no / no | - | Info / no |
| B's low idle RTT under A's loaded RTT | no / no | - | Info / no |
| only clean B has a high loaded RTT | Info / no | - | |
| B alone (1 session: not polluted) | Medium / yes | B's cable counts | |
| every point polluted | no / no | no | Medium / yes |
| B observer incident only | no / no; observer line says 1 | - | |
| A `f_evening_rtt`, only B has a cable, C | - | no | yes |
| A `f_evening_rtt`, only clean B has a cable, C | - | yes | |

## Done when

- [ ] Rows red on base: clean A, polluted B load drop, clean C -> no Bufferbloat ask, readiness not LoadOnly; polluted B RTT peak alone -> no bufferbloat.
- [ ] One-session and all-clean packs unchanged; golden diff none.
- [ ] Owned files: 

## How to check

Full CI; local golden check.

