---
id: 0415
title: Pack load asks and readiness leave out a polluted session
status: todo
priority: p2
size: s
depends: 0413
branch:
---

## Why

Review 0413 r1 f1 (should, CONFIRMED; reviews 0413 r1). Pre-existing. Clean A up, polluted B with one load drop, clean C up -> headline healthy (0413), but `add_counts` (crates/lw-support-report/src/facts.rs:151) counts B's `load_incidents`, so `load_only_fault` is true: a `Bufferbloat` ask at Medium and readiness `LoadOnly`. The RTT peak and idle RTT of B also feed the bufferbloat test. The pack contradicts its headline. Fix: the load counts and RTT read through `counted_sessions` (one rule). Also r1 f3: move `counted_sessions` to a free fn next to `counted_episodes` in pack_rules (re-export). Also r1 f4 (nit, PLAUSIBLE): `has_wired` in evening.rs:48 comes from all sessions; use counted sessions if the fix is free. Kind: behaviour change (pack). Model: Sonnet.

## Done when

- [ ] Rows red on base: clean A, polluted B load drop, clean C -> no Bufferbloat ask, readiness not LoadOnly; polluted B RTT peak alone -> no bufferbloat.
- [ ] One-session and all-clean packs unchanged; golden diff none.
- [ ] Owned files: 

## How to check

Full CI; local golden check.

