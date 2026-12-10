---
id: 0467
title: Test the listener not-seen reset after a working open (0463 review f1)
status: todo
priority: p2
size: s
depends: 0463
branch: t3/w84-batch1
---

## Why

Review `reviews/2026-12-09-0463-claude-opus-5-5-r1.md` f1: the reset `*not_seen = false` when an open works (crates/lw-run/src/rtnl_task.rs:76, and the same in sentinels_task.rs) has no test. Without it, a second real outage of the listener (open fails, open works, hot add, open fails) gives no second `NotSeen`. f2 (nit): a test loop that reopens with the old list can loop forever; limit the number of opens in the test sources. Kind: collector. Model: Sonnet.

## Done when

- [ ] One `follow()` test per listener: fail, work, add, fail gives `[NotSeen, NotSeen]`; red with the reset line removed.
- [ ] The fake sources limit the number of opens, so a wrong outer loop fails instead of hanging.
- [ ] No new Verdict, cause or Attribution; golden diff empty.

## How to check

Full CI on the CI host; show the new tests red with the reset removed.
