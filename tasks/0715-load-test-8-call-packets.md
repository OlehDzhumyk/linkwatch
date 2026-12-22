---
id: 0715
title: "Load test 8: small packets like a call, loss for each direction"
status: blocked
priority: p3
size: m
depends: 0713, 0683
branch:
---

## Why

TCP repeats lost packets, so it hides what a call feels. A small stream with numbers shows the loss for each direction. It needs no common clock.
Blocked: owner decisions and the pause (owner 2026-12-22). It waits for D1 and D2 of [docs/design/load-and-pair-tests.md](../docs/design/load-and-pair-tests.md) and for the word that work can start.
Specification: section 6 of that document.

## Done when

- [ ] 100 packets of 200 bytes per second in each direction, 30 s idle and in both loaded parts.
- [ ] Test with a relay that drops each 50th packet in one direction: 2 % in this direction, 0 % in the other. A count of round trips fails this test.
- [ ] A packet that came late or two times is not lost. A packet that our own socket dropped is not a loss of the network and is shown apart.
- [ ] Test: the clocks differ by 1 hour. The result is the same.
- [ ] The receiver sends no UDP packet to an address that did not return the random value. Test: a false sender address gets at most 3 times its own bytes.
- [ ] No text names a one-way delay.
- [ ] The brief has the context list of `docs/process/coordinator.md`. No web UI layout.

## How to check

Each check is a test that is red without the change; full CI on the CI host.

Files you own: `crates/lw-speed/**`, `crates/lw-model/src/model/load_test.rs`, `src/cli/load_test.rs`, `CHANGELOG.md`, `tasks/0715-*.md`
