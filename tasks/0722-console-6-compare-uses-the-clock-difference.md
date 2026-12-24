---
id: 0722
title: "Console 6: `compare` takes out a known clock difference"
status: todo
priority: p3
size: s
depends: 0721
branch:
---

## Why

A clock can be wrong and say "synchronized". Then `compare` joins the wrong seconds without a word.
Accepted by the owner, 2026-12-23. No work before the pause ends.
Specification: section 7 of [docs/design/console-and-meters.md](../docs/design/console-and-meters.md).

## Done when

- [ ] Two sessions with a difference to the same console: the difference between them is taken out when it is above 0.5 s, and the text says how much.
- [ ] Test: one session is 30 s ahead, both have the same outage. With the event: one common outage. Without it: today's result. The sign is right in both orders of the two sessions.
- [ ] Differences to two different consoles are not used. An error above 0.5 s: not used, and the text says why.
- [ ] A clock step in the session: the difference before the step is not used after it, and the warning of today stays.
- [ ] The tolerance of 2 s does not change (`crates/lw-core/src/compare.rs:43`).
- [ ] Sessions without the event: the same output as before.
- [ ] The brief has the context list of `docs/process/coordinator.md`. No web UI layout.

## How to check

Each check is a test that is red without the change; the checks of AGENTS.md "Verifying". Also the local-Docker check with the private sessions.

Files you own: `crates/lw-core/src/compare.rs`, `crates/lw-core/src/compare/**`, `CHANGELOG.md`, `tasks/0722-*.md`
