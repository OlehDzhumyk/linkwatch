---
id: 0834
title: "Small corrections of the texts and tests of the router rates"
status: doing
priority: p3
size: s
depends: 0829
branch: t3/task-0833
---

## Why

Review of 0829, round 1 (f1 to f5). No stored value is false. Some sentences are not exact, and one mutation survives.

## Done when

- [ ] f1: the texts say when the mark of a real reset never comes: after a long time at 0, when an overflow is possible in that time (34 minutes for 200,000,000 old packets). Places: the doc comment in `observer_samples.rs`, the TypeScript binding, `docs/LIMITS.md`.
- [ ] f2: `docs/LIMITS.md` says that a counter that stays 0 after a restart has no rate until it moves.
- [ ] f3: "a total of 0 gives no rate" names the exception: a counter that was never above 0 has the rate 0. Places: `docs/LIMITS.md`, `CHANGELOG.md`.
- [ ] f4: the state table of 0829 (row H2b) is exact: a counter that comes back from 0 with a small total can take the rates of all four a second time. Decide if the code can keep the other three rates.
- [ ] f5: a test fails when the held total is also dropped at the mark "no reset" (`counter_reset.rs`, `mark == Some(true)` to `mark.is_some()`).

## How to check

The test of f5 is red with the mutation. No golden file changes.

Files you own: `crates/lw-router/src/**`, `crates/lw-model/src/model/observer_samples.rs`, `src/web/ui/src/api/**`, `docs/LIMITS.md`, `CHANGELOG.md`, `tasks/0834-*.md`
