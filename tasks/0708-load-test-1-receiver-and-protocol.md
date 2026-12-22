---
id: 0708
title: "Load test 1: the receiver and the protocol between two own devices (library)"
status: todo
priority: p3
size: m
depends: 0642, 0577
branch:
---

## Why

The bytes that arrived are known only on the other device. linkwatch has no receiver today, so it cannot say how much the home network carries.
The owner accepted [docs/design/load-and-pair-tests.md](../docs/design/load-and-pair-tests.md) (2026-12-22). No work before the pause ends.
Specification: sections 4.2, 7 and 10 of that document.

## Done when

- [ ] A library in `lw-speed`: a receiver and a runner, one control connection, one data connection for each direction. The runner opens each connection. No command and no network traffic outside loopback.
- [ ] The speed is the receiver's byte count. Test: a sender that reports 2 times the bytes changes nothing. A receiver that sends no count gives "not measured", not the sender's number.
- [ ] The receiver sends no data before the right code came. Test: a connection without the code, with a used code and with an old code gets 0 data bytes; after 3 wrong codes the port is closed.
- [ ] The address rule: refused are a public address, a name, the gateway, an own address, a private address outside the subnet of the interface, and an interface that is a tunnel. A private address in another subnet is the row that a simple `is_private` check passes.
- [ ] Test: the control connection goes silent without a close. Both ends stop within 2 s, also when the data connection still takes bytes.
- [ ] 60 s and 5 GB are limits of each end by itself. Test: a peer that asks for more does not get more.
- [ ] One calculation of the rate with warm-up for `download` and this test. The pairing code moves out of `lw-web`; one copy exists.
- [ ] The library takes one permit (secret, role, address, end time) and does not know who carried it: the console of 0577 or a typed code (section 7.1).
- [ ] An ADR: two devices talk for one test, after a permit. Decision 4 of `measurer-quality.md` stays for `calibrate --pair`.
- [ ] The brief has the context list of `docs/process/coordinator.md`. No web UI layout.

## How to check

Each check is a test that is red without the change; full CI on the CI host. No real network is used.

Files you own: `crates/lw-speed/**`, `crates/lw-web/src/pairing/code.rs`, `crates/lw-web/src/pairing.rs`, new file for the code, `docs/adr/**`, `docs/ARCHITECTURE.md`, `tasks/0708-*.md`
