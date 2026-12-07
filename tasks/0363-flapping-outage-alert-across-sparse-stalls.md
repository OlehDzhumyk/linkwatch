---
id: 0363
title: "A flapping outage with sparse late ticks still sends its urgent alert"
status: doing
priority: p2
size: s
depends: 0343, 0365
branch: t3/w7-alerts
---

## Why

0343 review r1 f2 (Opus; owner 2026-12-07: a follow-up, not 0343). One good tick sets
`confirmed = false` in the overrun hold. With d = 3 and min_outage_s 10, the input
`DEAD x5, [STALL, DEAD, OK, DEAD, OK] x10` reaches the hold cap at tick 19, sets the mark, and
never clears it: no urgent alert at all. The same input with `DEAD` in place of `STALL` sends the
alert at tick 12. Master does the same. The 0343 table allows it (rules 8 and 14), but it goes
against the 0343 goal: sparse late ticks never hide an on-time outage that already shows.

## Done when

- [x] Decide (Opus): a new row in the 0343 state table for a flapping outage across sparse stalls,
      or a written reason why not. Record it here. (Decision below: row R31, rule 31.)
- [x] If a row: a `stall_tests::table` row that fails on master, and the fix.
      (`stall_tests::table::r31_...`; `OverrunHold::window_evidence`.)
- [ ] The review is recorded.

## Decision (Opus, 2026-12-07)

A new row and a new rule. The 0343 table file is not in this branch's file list, so the row and the
rule are recorded here; the code names this task.

- Rule 31: in a settle window (`Mode::Settling`) whose held verdict is failing, an evidence tick
  on time (class E) whose verdict is the held layer counts (`Settling.evidence`). G and late ticks
  between them do not reset the count. When it reaches `d`, the outage is confirmed again (as
  rule 11). The count does not run while the stall mark is set (then rule 11 alone confirms).
- Row R31: `DEAD x5, [STALL, DEAD, OK, DEAD, OK] x10`: RP from 2; no mark; u @16 (the window of
  tick 10 gets its 3rd evidence tick at 16; the bad run started at 2, task 0362). Master: mark from
  19 (cap), stays; hs @19, no u.

Reasons: (1) an E tick is a failure seen on time without our own activity: the 0343 evidence
class. `d` of them inside one window, with the layer that shows, is the same evidence as rule 11;
only a good tick broke the run (rule 8), and a good tick inside a flapping outage is no proof that
the host faked the failures. (2) A window over a good held verdict (R3, R4, R5, R16-R18, the
on-time flapping rows of task 0333) counts nothing: there the stall made the paths bad. (3) R1 and
R2 have no E tick after the outage, so their windows still reach the cap with the mark. R8 has one
E tick (fewer than `d`). (4) Without the mark condition, `[STALL, DEAD]` in turn
(`an_outage_shows_when_late_and_bad_ticks_come_in_turn`) cleared the mark at 25 and set it again
at 27 (late ticks do not break the count of a confirmed outage, D4): a mark that flips is worse
than one that stays, and there half of the ticks are late.

Not changed: every other `stall_tests::table` row and every unit row keeps its result (`cargo test
-p lw-run`: 89 passed). Task 0364 row H3 changes with it: L(RP) on every tick from 2, u @16.

## Review r1 (2026-12-07)

- neon f1 (must): window evidence counted across stall ticks with no bound, and confirmed before
  the window cap. Majority-late inputs confirmed with no mark and sent the urgent alert. Fixed:
  rule 31b in the 0343 table (cap first; evidence at least the late ticks of the window). Rows
  R32, R33 (red at 847cae0). R33 is hs @13 (traced: the window holds 4-12, the cap at the late
  tick 13; the review said @12). R30, R31 and every other row keep their result.
- Opus f2 (should): open, see the 0343 table ("Open"). Not closed by the f1 fix (probe: u RP @13).
  No row: a row would assert a known defect.

## Review r2 (2026-12-07)

- neon F1 (should): `evidence >= late` still confirmed 50 %-late stall tails with no mark.
  Fixed: strict `evidence > late` (rule 31b). Rows R34-R36 (red at the commit before the fix)
  give the results of the base again: hs @13, @14, @18. R31 keeps u @16 (3 evidence, 2 late).
- Open, not this task (to 0371): base resets Confirmed(Weak) to Idle on a good tick
  (`DEAD x3, STALL x5, DEAD, STALL x3, OK, DEAD`: u @13 on base and here).

## How to check

`TARGET_VOLUME=lw-target-local sh scripts/verify-changed.sh`, then full CI.
