---
id: 0845
title: "Tests and the time of the status codes of wpa_supplicant"
status: todo
priority: p2
size: s
depends: 0677
branch:
---

## Why

Review of 0677, round 3 (`reviews/*-0677-*-r3.md`). No disconnect is lost or has another time than before. But a status code can be stored late, and some mutations stay green.

## Done when

- [ ] f1: a status code has the time of its signal, or `docs/CONTRACTS.md` gives the true bound (up to about 13 s late). Prefer the time of the signal.
- [ ] f2: a test fails when the answer of a lookup goes to the codes of another device.
- [ ] f3: a test fails without the bound of the waiting list.
- [ ] f4: a test fails when a new connection does not count the waiting codes as lost.
- [ ] f5: check if the answer of a status code restarts an owner lookup that runs. If yes, correct it; if not, write the evidence.

## How to check

Each test is red with its mutation. The disconnects keep their times. No golden file changes.

Files you own: `crates/lw-run/src/managers_task.rs`, `crates/lw-run/src/managers_task/**`, `crates/lw-run/src/managers_task_tests.rs`, `docs/CONTRACTS.md`, `CHANGELOG.md`, `tasks/0845-*.md`
