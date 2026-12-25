---
id: 0842
title: "Tests and one text of the gap of a restart"
status: dropped
priority: p3
size: s
depends: 0827
branch:
---

## Why

Review of 0827, round 2 (f1 to f3) and round 1 (f6). The code is correct; some mutations of it stay green, and one text is too strong.

## Done when

- [ ] r2 f1: a row with a sleep before and after the last line and no clock step fails when the true gap becomes absent.
- [ ] r2 f2: a row where the line of the heartbeat is the last line, and a row for the lower bound of `possible`.
- [ ] r2 f3: `docs/CONTRACTS.md` names the two known cases that store a false `gap_s` without a mark.
- [ ] r1 f6: a test fails when `now` in `tick/timing.rs` reads the monotonic clock, if a later change gives the tick loop a clock from outside. If not, drop this box with the reason.
- [ ] 0843 r2 f1 and f2: `docs/LIMITS.md` (rare case after a restart: the restart can also come before the deletion) and `CHANGELOG.md` (the 500 body of the owner after a panic has a new text).

## How to check

Each row is red with its mutation (`restart_clock.rs`). No golden file changes.

Files you own: `crates/lw-store/src/restart_clock.rs`, `crates/lw-run/src/tick/**`, `docs/CONTRACTS.md`, `docs/LIMITS.md`, `CHANGELOG.md`, `tasks/0842-*.md`

## Dropped

2026-12-25: moved to 0845
