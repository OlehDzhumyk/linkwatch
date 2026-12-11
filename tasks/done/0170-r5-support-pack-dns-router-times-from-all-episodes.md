---
id: 0170
title: R5: support pack DNS and router asks list times from the newest 50 rows only
status: done
priority: p2
size: s
depends: 0162
branch: t3/tasks-0211-0170-support-pack
---

## Why

Found by the worker of 0162 (same bug class, left out of that task): the DNS and router time lists
of the support pack come only from the newest `MAX_ROWS` (50) table rows, like the ISP list did.
An older DNS or router episode then gets an ask without its time. Each ask lists at most 5 times.
The ask text counts incidents while the list holds episodes (a mixed incident, or one incident on
two paths): see task 0169 item 1. Model: Sonnet. Kind: behaviour change (golden diff explained
per entry if a fixture changes).

## Done when

- [x] A test with 51 episodes (the DNS one oldest) fails first; same for the router ask. Show both fail on the old code.
  Note: task 0195 already took these times from all episodes, so the test passes on 064017f. It
  fails when the times come from the table rows only (checked by a mutation in a scratch copy).
- [x] The times come from all unprovoked episodes, as `IspStamps::from_episodes` does for the ISP list (reuse it, do not copy it).
- [x] CHANGELOG `Unreleased` / Fixed. Full CI passes.

## How to check

`TARGET_VOLUME=lw-target-0170 scripts/ci.sh --docker` passes.
Files you own: `crates/lw-support-report/src/**`, `CHANGELOG.md`, `tasks/done/0170-*.md`.
