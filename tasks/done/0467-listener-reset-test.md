---
id: 0467
title: Test the listener not-seen reset after a working open (0463 review f1)
status: done
priority: p2
size: s
depends: 0463
branch: t3/w84-batch1
---

## Why

Review `reviews/2026-12-09-0463-claude-opus-5-5-r1.md` f1: the reset `*not_seen = false` when an open works (crates/lw-run/src/rtnl_task.rs:76, and the same in sentinels_task.rs) has no test. Without it, a second real outage of the listener (open fails, open works, hot add, open fails) gives no second `NotSeen`. f2 (nit): a test loop that reopens with the old list can loop forever; limit the number of opens in the test sources. Kind: collector. Model: Sonnet.

## Done when

- [x] One `follow()` test per listener: fail, work, add, fail gives `[NotSeen, NotSeen]`; red with the reset line removed.
- [x] The fake sources limit the number of opens, so a wrong outer loop fails instead of hanging.
- [x] No new Verdict, cause or Attribution; golden diff empty.

## How to check

Full CI on the CI host; show the new tests red with the reset removed.

## Result

- One test per listener, named `a_second_outage_after_a_working_open_says_not_seen_again`:
  rtnl (rtnl_task_tests.rs), uevent (sentinels_task.rs tests), journal (journal_task_tests.rs;
  the journal follow has the same reset). Each: open fails, open works, hot add, open fails ->
  two `NotSeen`.
- RED with the three reset lines removed (throwaway copy, not committed): the 3 new tests fail
  (`left: [NotSeen]`), the 6 other not_seen tests pass.
- Cap: `MAX_OPENS` = 10 in the rtnl and uevent test sources (also on the two 0463 tests); the
  journal helper already stops after 100 looks.
- No code change; no new Verdict, cause or Attribution; no golden file changes.
