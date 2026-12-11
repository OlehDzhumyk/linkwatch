---
id: 0509
title: A path without episodes has "down_s":-0.0 in the analyze JSON
status: done
priority: p3
size: xs
depends:
branch: t3/task-0509-down-s-zero
---

## Why

Found by task 0244 (2026-12-11). In `linkwatch analyze --json` the cable path that never had link
has `"down_s": -0.0`. Cause: `r.down_s = eps.iter().map(|e| e.duration_s).sum()` in
`crates/lw-core/src/analyze/stages/iface_report.rs`; the f64 sum of an empty iterator is -0.0.
The web report and the Markdown do not show it; a JSON reader (or Python) prints `-0.0`.

Synthetic reproduction: a session with one path that has no episode; `analyze --json` gives
`down_s` with a sign bit set.

## Done when

- [x] A path with no episode has `"down_s": 0.0`; a row in an existing report table fails on base.
- [x] No golden file changes, or each changed entry is named in the commit.

## How to check

`FULL=1 ak ci remote` GREEN.
