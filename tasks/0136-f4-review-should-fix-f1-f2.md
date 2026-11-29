---
id: 0136
title: F4: should-fix items from the F1+F2 quality review
status: todo
priority: p1
size: m
depends: 
branch: 
---

## Why

The Opus quality review of F1 and F2 found defects that cost memory, CPU or accuracy on a real host.

## Done when

- [ ] `session/live.rs`: a gzip that is half done (bigger `.gz`, the plain file still there) is not `Written`; no full re-read.
- [ ] `run/tick.rs`: the live verdict is held over overrun ticks for at most N ticks in a row (named constant).
- [ ] `analyze/minutes.rs`: after the clock steps back, samples of an earlier minute are merged, not dropped.
- [ ] `analyze/stages/cross_path.rs`: coverage and no-link lookups use `partition_point`, not a linear scan.
- [ ] `analyze/markdown.rs`: the period header prints the offset (`UTC+02:00`), not "local time"; `f_lines_cut` uses session time.
- [ ] Each item has a test that fails without the fix.

## How to check

`TARGET_VOLUME=lw-target-<task> scripts/ci.sh --docker` passes. Explain any golden diff entry by entry (ADR 0003).
