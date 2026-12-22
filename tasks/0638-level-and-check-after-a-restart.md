---
id: 0638
title: "After a restart that continues the session, `level` and `check` say that linkwatch is not running"
status: done
priority: p1
size: s
depends:
branch: t3/task-0638
---

## Why

Found on a real host on 2026-12-22 after an update of the package. A clean stop writes `summary.json`. The next start
continues the same session and leaves the file there. `live_session_dir` (`crates/lw-run/src/level_task.rs`) takes any
session with this file as closed, so `linkwatch level` and `linkwatch check` say "not known, linkwatch is not running"
while the service records and its heartbeat is one second old. Each update and each `systemctl restart` gives this.

## Done when

- [x] A session that a new run continued counts as running, also with the `summary.json` of the run before it.
- [x] A session that was stopped cleanly some seconds ago counts as not running, also with a fresh heartbeat.
- [x] Each other reader that takes `summary.json` as "closed" is checked and named here, with the result.
- [x] A test with stop, start in the same session, then `level` and `check` (red on master).

## How to check

Full CI.

## Result

One rule, `lw_store::newest_run_stopped`: the run that wrote the event line with the highest `seq` also wrote a `stop`
event. `live_session_dir` asks it only when `summary.json` is there. The file stays at a restart, because the web shows
its numbers until the next stop. The format does not change, so sessions of older versions work too.

Readers of `summary.json` that take it as "closed":

| Reader | Result |
|---|---|
| `live_session_dir` (`level`, `check`) | fixed here |
| `sessions` in `src/cli/reports.rs` | wrong: it prints `done` for a continued session that records now. Not changed here (a follow-up can call the new rule) |
| `unfinished` in `crates/lw-run/src/session_choice.rs` (also the "next start" lines of `check`) | a continued run that crashed counts as closed: the next start continues it only within 12 h of the last heartbeat, not at any age as after a crash of a first run. Not changed: another start rule needs a decision |
| `crates/lw-web/src/api/` `index.rs`, `sessions.rs`, `site.rs` | correct: they read the numbers only; the running session comes from the live state |

Limit: when the full disk loses the `stop` event but `summary.json` is written, the session counts as running until the
heartbeat is too old (60 s, or 3 heartbeat periods).
