---
id: 0834
title: "Small corrections of the texts and tests of the router rates"
status: done
priority: p3
size: s
depends: 0829
branch: t3/task-0833
---

## Why

Review of 0829, round 1 (f1 to f5). No stored value is false. Some sentences are not exact, and one mutation survives.

## Done when

- [x] f1: the texts say when the mark of a real reset never comes: after a long time at 0, when an overflow is possible in that time (34 minutes for 200,000,000 old packets). Places: the doc comment in `observer_samples.rs`, the TypeScript binding, `docs/LIMITS.md`.
- [x] f2: `docs/LIMITS.md` says that a counter that stays 0 after a restart has no rate until it moves.
- [x] f3: "a total of 0 gives no rate" names the exception: a counter that was never above 0 has the rate 0. Places: `docs/LIMITS.md`, `CHANGELOG.md`.
- [x] f4: the state table of 0829 (row H2b) is exact: a counter that comes back from 0 with a small total can take the rates of all four a second time. Decide if the code can keep the other three rates.
- [x] f5: a test fails when the held total is also dropped at the mark "no reset" (`counter_reset.rs`, `mark == Some(true)` to `mark.is_some()`).

## Row H2b of the state table of 0829, exact (f4)

| Case | Totals | Stored state | Cause |
|---|---|---|---|
| H2b | 0 in one counter, no other total is a proof | no rate of the four at the first 0; the next zeros take only their own rate; the first small total above 0 takes the rates of all four again; then all four have a rate | reset or failed read |

Decision: the code does not keep the other three rates at that small total. The 0 can be a failed read, and then the router cleared its counters between the 0 and this poll. When all other totals are already above their old values, only this counter shows the reset, and the three rates are too low (review of 0833, f1: 3.27 packets/s in place of 6). Nobody can tell this from a real start at 0. A missing rate with its cause (`no_rate`) is better than a false one.

## How to check

The test of f5 is red with the mutation. No golden file changes.

Files you own: `crates/lw-router/src/**`, `crates/lw-model/src/model/observer_samples.rs`, `src/web/ui/src/api/**`, `docs/LIMITS.md`, `CHANGELOG.md`, `tasks/0834-*.md`
