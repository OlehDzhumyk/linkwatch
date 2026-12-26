---
id: 0721
title: "Console 5: the clock difference is in the session of the meter"
status: todo
priority: p3
size: s
depends: 0719
branch:
---

## Why

Two copied sessions can be compared only when the difference of their clocks is in them. The console knows it; the meter must store it.
Accepted by the owner, 2026-12-23.
Specification: section 7 of [docs/design/console-and-meters.md](../docs/design/console-and-meters.md).

Correction, 2026-12-26 (backlog check; it wins over the text of this file): the event kinds are in `crates/lw-model/src/model/event_kind.rs`, not `model.rs`.

## Done when

- [ ] Event `clock_diff {console, diff_ms, err_ms}` in the session of the meter: at the start, each hour, and after a change above 100 ms. `console` is a random id, no name and no address.
- [ ] The console stores its own zero line with the same id, so a pair "console and meter" works too.
- [ ] The value is the look with the shortest round trip of the last ten. Test: nine looks with a slow way back and one fast look give the value of the fast one. A mean fails this test.
- [ ] No answer or no console: no event. Never a difference of 0 that nobody measured.
- [ ] A step of the system clock between two looks: the next event has the new value and does not wait for the hour.
- [ ] An old reader loads the session (compat fixture). A session without the event gives the same report: no golden file changes.
- [ ] The brief has the context list of `docs/process/coordinator.md`. No web UI layout.

## How to check

Each check is a test that is red without the change; the checks of AGENTS.md "Verifying". Also the local-Docker check with the private sessions.

Files you own: `crates/lw-run/src/meters/**`, `crates/lw-model/src/model.rs` (one event kind), `testdata/compat/**`, `CHANGELOG.md`, `tasks/0721-*.md`
