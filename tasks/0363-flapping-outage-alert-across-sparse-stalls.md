---
id: 0363
title: "A flapping outage with sparse late ticks still sends its urgent alert"
status: todo
priority: p2
size: s
depends: 0343, 0365
branch:
---

## Why

0343 review r1 f2 (Opus; owner 2026-12-07: a follow-up, not 0343). One good tick sets
`confirmed = false` in the overrun hold. With d = 3 and min_outage_s 10, the input
`DEAD x5, [STALL, DEAD, OK, DEAD, OK] x10` reaches the hold cap at tick 19, sets the mark, and
never clears it: no urgent alert at all. The same input with `DEAD` in place of `STALL` sends the
alert at tick 12. Master does the same. The 0343 table allows it (rules 8 and 14), but it goes
against the 0343 goal: sparse late ticks never hide an on-time outage that already shows.

## Done when

- [ ] Decide (Opus): a new row in the 0343 state table for a flapping outage across sparse stalls,
      or a written reason why not. Record it here.
- [ ] If a row: a `stall_tests::table` row that fails on master, and the fix.
- [ ] The review is recorded.

## How to check

`TARGET_VOLUME=lw-target-local sh scripts/verify-changed.sh`, then full CI.
