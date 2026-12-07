---
id: 0364
title: "The live view shows when the host stall mark is set"
status: todo
priority: p2
size: s
depends: 0343, 0365
branch:
---

## Why

0343 reviews r2 and r3 (Opus and gemini-4-neon). `OverrunHold` sets a host-stall mark, but the
mark reaches only the outage alert. `LiveVerdict` and the live snapshot have no field for it. So
the web live view and the headline show a plain layer verdict (for example RouterProblem after
more than `MAX_HELD_OVERRUN_TICKS` late ticks in a confirmed outage, rule 1) while the host is
stalled. A person reads a network fault where the measuring host is to blame.

## Done when

- [ ] Decide (Opus): the mark as a field on the live verdict, or the shown verdict becomes
      inconclusive while the mark is set. Record it here.
- [ ] The live snapshot, web live view (`locale_en.ts`, `locale_uk.ts`) and headline say that the
      host stalled. A test fails when the mark is set and the live view shows no caveat.
- [ ] ts-rs bindings and UI `dist` committed if the API type changes.
- [ ] The review is recorded.

## How to check

`ak ci remote`, then the UI build from the repo root.
