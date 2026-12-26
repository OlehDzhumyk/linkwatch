---
id: 0694
title: "Record the device history; no value in logs, alerts and sessions"
status: todo
priority: p1
size: l
depends: 0691, 0692, 0693
branch:
---

## Why

Owner 2026-12-22: a history of the devices of a network, with a warning, delete, automatic delete and hiding. The owner accepted the specification (D1 a, D2 a, D3 a) and ADR 0026 on 2026-12-22.
Specification: [docs/design/home-devices.md](../docs/design/home-devices.md), sections 3, 4.1, 6.2, 6.3 and 8.1.

Correction, 2026-12-26 (backlog check; it wins over the text of this file): the DEBUG lines are now `observer.rs:173` and `probe/mod.rs:214`, `:231`, `:244`. 0667 is merged, so the `reader_state` box applies.

## Done when

- [ ] A task in `lw-run` reads the table each 60 s and takes the results of the sweep, only as section 3.1 permits. Without a yes nothing is stored: a test runs it for each row "no" and finds no file.
- [ ] At home with a yes the sweep runs each 900 s when `lan_s = 0`. In another network without its switch no echo is sent, also with `lan_s > 0` and home mode on: a test counts the echoes.
- [ ] "Off" while a sweep runs: it stops before its next group, nothing is stored (test). The same for a change of the network.
- [ ] Automatic delete runs at the start, each hour, and for each reader; also for networks that are not here now, and while the recording is off.
- [ ] A write at most once per hour, at a stop, and at once for an action. Low disk: section 7.
- [ ] Tests `no_log_line_has_a_value_of_the_device_history` (to TRACE), `no_alert_has_a_value_of_the_device_history`, `no_session_file_has_a_value_of_the_device_history`. Each first proves that the value is in the store.
- [ ] The DEBUG lines with an address of a device are masked: `serve.rs:31,36`, `token_guard.rs:151`, `observer.rs:93` (also its error text), `lw-sense` `probe/mod.rs:192`, and each other one that a search finds.
- [ ] `reader_state` says when the table could not be read, if task 0667 is merged. The event has no value of a device.

## How to check

The tests; the checks of AGENTS.md "Verifying". A run of 1 h on the lab host with an invented yes file only if the owner agrees; the report has numbers, no values.

Files you own: new `crates/lw-run/src/device_history_task.rs`, new `crates/lw-run/src/device_history_task/**`, `crates/lw-run/src/observer.rs`, `crates/lw-run/src/lib.rs`, `crates/lw-run/src/background.rs`, `crates/lw-run/src/session_run.rs`, `crates/lw-web/src/serve.rs`, `crates/lw-web/src/token_guard.rs`, `crates/lw-sense/src/probe/mod.rs`, `CHANGELOG.md`, `tasks/0694-*.md`
