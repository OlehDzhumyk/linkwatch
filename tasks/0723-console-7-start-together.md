---
id: 0723
title: "Console 7: a new measurement on all meters, each with its place"
status: todo
priority: p3
size: s
depends: 0719
branch:
---

## Why

`compare` needs the same time at two places. Today a person must go to each device and start there.
Accepted by the owner, 2026-12-23. No work before the pause ends.
Specification: section 8 of [docs/design/console-and-meters.md](../docs/design/console-and-meters.md).

## Done when

- [ ] `sudo linkwatch meters start` begins a new measurement on this device and on each paired meter that answers and gives the right `control`.
- [ ] `meters place <name> <place>` sets the place for the next measurement of a meter. It goes into `point` of the session of this meter. A meter with a site file refuses an unknown point and names its own points.
- [ ] One meter refuses or is silent: the others start, and the text names it. Test with a meter in the middle of the list that is silent.
- [ ] A key with `view` only gets 403. A meter that runs a load test refuses with its reason.
- [ ] The same order two times within 10 s gives one new session, not two.
- [ ] No text says "stop": a service always measures.
- [ ] The brief has the context list of `docs/process/coordinator.md`. No web UI layout.

## How to check

Each check is a test that is red without the change; the checks of AGENTS.md "Verifying".

Files you own: `crates/lw-run/src/meters/**`, `crates/lw-web/src/link_routes.rs`, `src/cli/meters.rs`, `README.md`, `CHANGELOG.md`, `tasks/0723-*.md`
