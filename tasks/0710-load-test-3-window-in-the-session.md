---
id: 0710
title: "Load test 3: the session knows the time of the load"
status: todo
priority: p3
size: m
depends: 0708, 0760
branch:
---

## Why

Our own load must not be a fault of the network. The marks of the internet speed test cannot be used: they would make a false `f_bufferbloat` and a false "turn on SQM".
The owner accepted [docs/design/load-and-pair-tests.md](../docs/design/load-and-pair-tests.md) (2026-12-22).
Specification: section 9 of that document.

Correction, 2026-12-26 (backlog check; it wins over the text of this file): the event kinds are in `crates/lw-model/src/model/event_kind.rs`. The lock comes from 0760.

## Done when

- [ ] The service stores `load_test` with `phase: start` and `until`, and waits until the line is in the file. Only then the caller may open a port or connect. Test: the store fails, and the caller gets a refusal.
- [ ] A session with a home test at 300 Mbit/s and a delay of 200 ms has no `f_bufferbloat`, no SQM ask and no new internet speed. Red when the test sets `speedtest_active` or writes a `speed` record.
- [ ] An outage of 5 s on the tested path in the window is own load in the report **and** in the live view: no network alert. An outage of 60 s is judged by the rules of today.
- [ ] The other path of the same device: the router answers and the internet does not, for 6 s in the window: network evidence. Red when rule A15b is copied without a condition. The router does not answer there: own load.
- [ ] An idle Wi-Fi path beside the tested cable: the window is not in its usual channel load.
- [ ] The role `nearby` (a test between two other devices): the rule for "another path" holds for all paths of this device. Test: the router answers and the internet does not, for 6 s: network evidence.
- [ ] No result came: the window ends at `until`. Scans, the LAN sweep and the internet speed test wait in the window, and run after it.
- [ ] An old reader loads the session and names no network fault for the window (compat fixture). A session without the event gives the same report as before: no golden file changes.
- [ ] The scenario is in the end-to-end table of 0657, if that task is done.
- [ ] The brief has the context list of `docs/process/coordinator.md`. No web UI layout.

## How to check

Each check is a test that is red without the change; the checks of AGENTS.md "Verifying". Also the local-Docker check with the private sessions.

Files you own: new `crates/lw-run/src/load_intake.rs`, `crates/lw-run/src/{speedtest_flag,background,busy_channel,wifi_tasks}.rs`, `crates/lw-run/src/tick/open_run.rs`, `crates/lw-model/src/model.rs` (one event kind), `crates/lw-core/src/analyze/ingest/**`, `crates/lw-core/src/analyze/stages/shared_wan.rs`, `testdata/compat/**`, `CHANGELOG.md`, `tasks/0710-*.md`
