---
id: 0256
title: R6h: store close cancels queued compressions at once and waits only for the running one (after 0252)
status: done
priority: p1
size: xs
depends: 0252
branch: t3/implement-task-0256
---

## Why

Follow-up of 0252 (worker report, decided by the coordinator). `close` waits up to 60 s for the
compression queue, then cancels; `deploy/linkwatch.service` has `TimeoutStopSec=20`, so a stop during
a long queue can make systemd kill the service, and a session switch waits too. Fix: `close` cancels
the queued compressions at once and waits only for the running one (bounded well under 20 s); the
next open compresses what is left. A test shows that close does not wait for queued files.

Model: Sonnet. Kind: behaviour change (store).

## Done when

- [x] The test fails on master and passes after the fix; full CI passes; no golden change.

## How to check

Device CI (task 0248) or `TARGET_VOLUME=lw-target-0256 scripts/ci.sh --docker`.
Files you own: `crates/lw-store/src/**`, `CHANGELOG.md`, `tasks/done/0256-*.md`.

