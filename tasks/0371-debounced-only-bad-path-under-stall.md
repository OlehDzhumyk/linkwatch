---
id: 0371
title: "A path bad only in its debounced state must not make an urgent layer during a host stall"
status: todo
priority: p1
size: m
depends: 0363
branch:
---

## Why

Review 0364 Opus r1 f2, confirmed by the 0363 worker in round 2 (2026-12-07). Input (d=3, settle=4,
cap=9, min_outage_s=10): `DEAD x5, OK, [STALL, WIFI_DEAD x2] x8`. Late ticks keep `eth0` debounced bad
while its instant state is good. The shown layer becomes `router_problem` (truth: `wifi_problem`) and an
urgent `outage:router_problem` goes out @13; the stall mark comes only @21. The same class exists on
base in Confirmed mode: rule 24 shows `of_tick` of the held layer. The open case is written in the 0343
State table under "Open".

## Done when

- [ ] A tick fact (name chosen by the agent) says "this path is bad only in its debounced state". Settling
      (rule 31, 31b) and Confirmed mode (rule 24) do not count such a path as layer evidence.
- [ ] The input above sends no urgent `router_problem`; it sends the true layer or the stall mark. A row
      in the 0343 table; it fails on the base commit (field `RED:`).
- [ ] A real outage on on-time ticks (I2, I2b, R10, R11, R31) keeps its alert time. All other rows unchanged.
- [ ] The 0343 "Open" list no longer names the case.

## How to check

`ak check fast`; full CI; local golden check (no golden change, or each entry explained).
Opus worker and Opus + neon review (observer rule, urgent alerts).
