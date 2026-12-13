---
id: 0522
title: "Statistics: day 1 is not empty; today shows as measuring, not as not measured"
status: done
priority: p2
size: s
depends:
branch: t3/task-0522
---

## Why

Journey audit J1 (task 0517, gap G5). Run of the 1.0.0 .deb on 2026-12-13: with the service
running, `GET /api/stats?period=day` gave `days: {total: 1, measured: 0, not_measured: 1}` and
`paths: []`; week and month gave the same. The view reads only daily summaries
(`crates/lw-session/src/stats.rs`), and the summary of today exists only after the UTC day ends.
So on day 1 a person opens Statistics and sees "0 of 1 days measured" while the service
measures. The panel hint says "from the daily summaries (UTC days)", not "today shows tomorrow".
Kind: behaviour (stats and UI text). Model: Sonnet; Opus if the fix adds a live summary of today.

## Done when

Decision (owner 2026-12-13): a). Today is a third class `StatsDays.today`; no live summary of today.

- [x] Decision in the task (worker, with a reason): a) today counts as a third class "today,
      in progress" (not in `not_measured`), and the panel says when it shows; or b) a partial
      summary of today from the open session is added to the stats.
- [x] `StatsDays` (ts-rs binding regenerated and committed) and the UI show the decision; EN and
      natural UK text.
- [x] A test of `stats()` with an open session that started today: it fails when today counts
      as `not_measured`.
- [x] CHANGELOG `Unreleased`.

## How to check

`cargo test -p lw-session` and `npm run check` on the CI host. Put today back into
`not_measured`: the new test fails.
