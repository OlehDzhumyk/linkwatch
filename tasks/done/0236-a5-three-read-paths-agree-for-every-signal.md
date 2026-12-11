---
id: 0236
title: A5: one agreement test: live, full load and `--reclassify` give the same report for every fixture and every new signal
status: done
priority: p2
size: m
depends: 0217
branch: t3/three-read-paths-agree-on-base
---

## Why

Architecture note 2026-12-03: most defects of reviews 3-5 were disagreements between the three read
paths (`LiveSession`, `session::load`, `--reclassify`). Today the agreement tests cover some signals
(hop state, scan tail). Each new diagnostic (0219-0228) adds a signal that must give the same answer
on all three paths.

Write one table-driven test in `lw-session` that runs every golden fixture (and every synthetic
fixture a task adds) through all three paths, with a live refresh split at several points, and
compares the reports field by field (verdict, attribution counts, episodes, blinds, headline code).
Add one line to the task template in
`tasks/README.md`: "a new signal adds a fixture to the agreement table".

Scenarios: (1) a fixture with a hop change, a clock step back and a scan tail: all three equal. (2) a
deliberately broken path (a scratch change that skips the scan tail in live only) makes the test fail.

Model: Sonnet. Kind: preparation (decided by the coordinator for the owner, 2026-12-03).

## Done when

- [x] The table runs all golden fixtures through the three paths and fails on a scratch change that breaks one path (shown). Full CI passes.

## How to check

`TARGET_VOLUME=lw-target-0236 scripts/ci.sh --docker`.
Files you own: `crates/lw-session/src/**`, `tasks/README.md`, `tasks/done/0236-*.md`.
