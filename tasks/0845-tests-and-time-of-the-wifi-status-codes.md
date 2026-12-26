---
id: 0845
title: "Tests and the time of the status codes of wpa_supplicant"
status: done
priority: p2
size: s
depends: 0677
branch: t3/task-0845
---

## Why

Review of 0677, round 3 (`reviews/*-0677-*-r3.md`). No disconnect is lost or has another time than before. But a status code can be stored late, and some mutations stay green.

## Done when

- [x] f1: a status code has the time of its signal, or `docs/CONTRACTS.md` gives the true bound (up to about 13 s late). Prefer the time of the signal.
- [x] f2: a test fails when the answer of a lookup goes to the codes of another device.
- [x] f3: a test fails without the bound of the waiting list.
- [x] f4: a test fails when a new connection does not count the waiting codes as lost.
- [x] f5: check if the answer of a status code restarts an owner lookup that runs. If yes, correct it; if not, write the evidence.
- [x] From 0842 (reviews of 0827, r2 f1): a row with a sleep before and after the last line and no clock step fails when the true gap becomes absent (`crates/lw-store/src/restart_clock.rs`).
- [x] From 0842, r2 f2: a row where the line of the heartbeat is the last line, and a row for the lower bound of `possible`.
- [x] From 0842, r2 f3: `docs/CONTRACTS.md` names the two known cases that store a false `gap_s` without a mark.
- [x] From 0842, 0843 r2 f1 and f2: `docs/LIMITS.md` (after a restart, the restart can also come before the deletion) and `CHANGELOG.md` (the 500 body of the owner after a panic has a new text).

Results:

- f1: the second option. A status code has the time of the write, and `docs/CONTRACTS.md` gives the true bound: about 2 s with
  one device, about 60 s with 30, more by a sleep. The time of the signal was tried and removed (review of 0845, round 1): a
  line with an earlier time than its neighbours gave a false clock step, a false `driver_reset_soft` and a wrong `gap_s`.
- f5: yes, it did. Each answer for a status code (and each end of a window) dropped `Reader::next`, and the next read
  started the owner call again. The call is now a task of its own (`crates/lw-sense/src/managers/inbox.rs`).

## How to check

Each test is red with its mutation. The disconnects keep their times. No golden file changes.

Files you own: `crates/lw-run/src/managers_task.rs`, `crates/lw-run/src/managers_task/**`, `crates/lw-run/src/managers_task_tests.rs`, `crates/lw-store/src/restart_clock.rs`, `docs/CONTRACTS.md`, `docs/LIMITS.md`, `CHANGELOG.md`, `tasks/0845-*.md`

## Follow-ups

- The reader still waits for the name lookups of the other events, at most 2 s each. A signal that comes in this time is
  taken late, and its time is late too, as before.
