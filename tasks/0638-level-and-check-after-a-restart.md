---
id: 0638
title: "After a restart that continues the session, `level` and `check` say that linkwatch is not running"
status: todo
priority: p1
size: s
depends:
branch:
---

## Why

Found on a real host on 2026-12-22 after an update of the package. A clean stop writes `summary.json`. The next start
continues the same session and leaves the file there. `live_session_dir` (`crates/lw-run/src/level_task.rs`) takes any
session with this file as closed, so `linkwatch level` and `linkwatch check` say "not known, linkwatch is not running"
while the service records and its heartbeat is one second old. Each update and each `systemctl restart` gives this.

## Done when

- [ ] A session that a new run continued counts as running, also with the `summary.json` of the run before it.
- [ ] A session that was stopped cleanly some seconds ago counts as not running, also with a fresh heartbeat.
- [ ] Each other reader that takes `summary.json` as "closed" is checked and named here, with the result.
- [ ] A test with stop, start in the same session, then `level` and `check` (red on master).

## How to check

Full CI.
