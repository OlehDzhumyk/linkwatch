---
id: 0709
title: "Load test 2: each end measures itself and the delay to the router"
status: blocked
priority: p3
size: m
depends: 0708, 0684
branch:
---

## Why

A slow second device looks like a slow network. Each end must say if it was at its own limit, and how late the router answered.
Blocked: owner decisions and the pause (owner 2026-12-22). It waits for D1 and D2 of [docs/design/load-and-pair-tests.md](../docs/design/load-and-pair-tests.md) and for the word that work can start.
Specification: sections 4.2, 5.1 and 9.3 of that document.

## Done when

- [ ] Each end gives its facts for the idle part and for each direction: connection kind, link speed, busiest core, late timer, loopback speed, delay to the router (5 per second), repeated bytes, time with a closed receiver window.
- [ ] A value that was not read is a missing field and has its name in a list. Test: a system without a busiest core gives no `core_max_pct`, not 0, and "not read" names it.
- [ ] Test: a receiver that reads slowly is seen as the limit by its own facts. The mean CPU of all cores stays low in this test, so a rule on the mean fails it.
- [ ] The delay code and the timer code of `calibrate` are used, not copied.
- [ ] The facts of the other end have no address, no host name, no interface name and no Wi-Fi name (test on the bytes that are sent).
- [ ] The brief has the context list of `docs/process/coordinator.md`. No web UI layout.

## How to check

Each check is a test that is red without the change; full CI on the CI host.

Files you own: `crates/lw-speed/**`, `crates/lw-check/src/calibrate.rs`, new `crates/lw-model/src/model/load_test.rs`, `tasks/0709-*.md`
