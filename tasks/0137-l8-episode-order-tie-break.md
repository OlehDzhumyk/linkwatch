---
id: 0137
title: L8: episodes that start in the same second are ordered by arrival, not by a stable key
status: done
priority: p1
size: s
depends: 
branch: t3/stable-episode-order-median-nan
---

## Why

`stages::episodes::finalize` sorts episodes by start time only. When two paths go bad in the
same second, the order of `episodes` and of the `a_other_path` evidence depends on the order in
which samples arrived. The same data can give a different report. G7's interleave proptest
found it; the test now avoids equal starts.

## Done when

- [x] Episodes sort by (start, interface name) or another stable key, in one place.
- [x] The G7 determinism proptest allows equal starts again and passes.
- [x] Every golden diff is explained entry by entry (`Golden-change:` trailer).

## How to check

`TARGET_VOLUME=lw-target-<task> scripts/ci.sh --docker` passes. Explain any golden diff entry by entry (ADR 0003).
