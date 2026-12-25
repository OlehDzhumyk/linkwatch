---
id: 0727
title: "Console 11: tell the other meters about a load test"
status: blocked
priority: p3
size: s
depends: 0720
branch:
---

## Why

Blocked, 2026-12-25: it waits for the console 0720 and a second meter.

A third device in the home can store a busy channel or a short fault of the network while two others test. With two devices in the home this task changes nothing, so the first load test does not wait for it.
Accepted by the owner, 2026-12-23.
Specification: section 6, "The notice", and row G5 of section 11 of [docs/design/console-and-meters.md](../docs/design/console-and-meters.md).

## Done when

- [ ] Before the load, the console sends `{id, from now, at most 75 s}` to each other paired meter. This meter stores `load_test` with the role `nearby`.
- [ ] A meter that does not answer the notice does not stop or delay the test by more than 1 s. The text at the console names it.
- [ ] The notice needs the right `load` (else 403). Notices have their own limit of 6 per hour (K10 of `docs/design/feature-map.md`). Test: six notices do not stop a permit, the seventh notice is refused.
- [ ] A notice that asks for more than 75 s gets 75 s. The own clock of the meter ends the window (row G5).
- [ ] Test: in the window the router answers and the internet does not, for 6 s: still network evidence. The notice never adds blame.
- [ ] The brief has the context list of `docs/process/coordinator.md`. No web UI layout.

## How to check

Each check is a test that is red without the change; the checks of AGENTS.md "Verifying".

Files you own: `crates/lw-run/src/meters/**`, `crates/lw-web/src/link_routes.rs`, `CHANGELOG.md`, `tasks/0727-*.md`
