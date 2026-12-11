---
id: 0281
title: "compare: a session with no measured time prints 0.00 % and can be named the worst point"
status: done
priority: p1
size: s
depends:
branch:
---

## Why

Found by the 0268 worker and confirmed by its reviewer: `crates/lw-core/src/compare.rs` still builds
rows, "Best vs worst" and the Markdown tables from 0.0 for a session with no measured time. 0268
fixed only the support pack. Also: `max_hours` in `lw-support-report` counts the hours of an
unmeasured session; the pack drops the whole best/worst line when the unmeasured point is "worst".

## Done when

- [x] A test that fails first: an unmeasured session shows "no data" on CLI, web and Markdown compare.
- [x] Best/worst compares only measured points.
- [x] Owned files: crates/lw-core/src/compare.rs, crates/lw-support-report/**, src/web/ui/**, CHANGELOG.md

## How to check

Synthetic data only. Full CI passes.

## Follow-ups

- The measured rule lives in two places: `points.rs::has_measured_time` and `compare.rs` (`SessionRow.measured`). Make `points.rs` read `row.measured`. -> 0352.
- The Markdown compare row blanks `observer incidents` for a session without ticks. Print the real count. -> 0352.
- The Markdown `hours` column shows the span next to "no data". Decide whether it should say "no data" too. -> 0352 (decision there).
