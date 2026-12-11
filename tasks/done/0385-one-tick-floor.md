---
id: 0385
title: One analyze::limits::tick_floor; attribution limits private again
status: done
priority: p3
size: xs
depends:
branch: t3/w14-0385
---

## Why

Architecture review 12 f6. Task 0212 made all of `analyze::attribution::limits` `pub(super)` to share
`MIN_TICK_S`. Five copies of `tick_s.max(MIN_TICK_S)`: `attribution.rs`, `attribution/candidates.rs`,
`stages/facts.rs`, `ingest/record.rs`, `stages/iface_report.rs`.

Kind: refactor (no golden change). Model: Sonnet or Haiku.

## Done when

- [x] One `analyze::limits::tick_floor(tick_s)` with the constant and its reason; five callers use it.
- [x] `attribution::limits` is private again.

## How to check

Full CI on the CI host; no golden file changes.

## Follow-ups

- The table in docs/INCIDENT-ATTRIBUTION.md §6a lists `WEAK_SIGNAL_DBM` without its place; it is in
  `lw_model::limits`, not in `attribution::limits`. This was so before this task.
