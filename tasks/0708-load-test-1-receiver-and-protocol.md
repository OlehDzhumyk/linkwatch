---
id: 0708
title: "Load test 1: the receiver and the protocol between two own devices (library)"
status: todo
priority: p3
size: m
depends: 0642, 0717
branch:
---

## Why

The bytes that arrived are known only on the other device. linkwatch has no receiver today, so it cannot say how much the home network carries.
The owner accepted [docs/design/load-and-pair-tests.md](../docs/design/load-and-pair-tests.md) (2026-12-22). No work before the pause ends.
Specification: sections 4.2, 7 and 10 of that document; the permit: section 5 of [docs/design/console-and-meters.md](../docs/design/console-and-meters.md).

## Done when

- [ ] A library in `lw-speed`: a receiver and a runner, one control connection, one data connection for each direction. The runner opens each connection. No command and no network traffic outside loopback.
- [ ] The speed is the receiver's byte count. Test: a sender that reports 2 times the bytes changes nothing. A receiver that sends no count gives "not measured", not the sender's number.
- [ ] The receiver sends no data before the other end proved the secret S of the permit. Test: a connection without the proof, with a proof for another random value, with a used S and after the 30 s for the start gets 0 data bytes. After 10 wrong proofs the port is closed.
- [ ] The receiver reads only from the address in the permit. Test: another address with the right S is closed at once. The runner also checks the proof of the receiver before it sends data.
- [ ] The address rule: refused are a public address, a name, the gateway, an own address, a private address outside the subnet of the interface, and an interface that is a tunnel. A private address in another subnet is the row that a simple `is_private` check passes.
- [ ] Test: the control connection goes silent without a close. Both ends stop within 2 s, also when the data connection still takes bytes.
- [ ] 60 s and 5 GB are limits of each end by itself. Test: a peer that asks for more does not get more.
- [ ] One calculation of the rate with warm-up for `download` and this test.
- [ ] The library takes one permit of `lw-meters` (0717) and knows no console, no key K and no file. All times are durations on the own clock.
- [ ] An ADR: two devices talk for one test, after a permit. Decision 4 of `measurer-quality.md` stays for `calibrate --pair`.
- [ ] The brief has the context list of `docs/process/coordinator.md`. No web UI layout.

## How to check

Each check is a test that is red without the change; the checks of AGENTS.md "Verifying". No real network is used.

Files you own: `crates/lw-speed/**`, `docs/adr/**`, `docs/ARCHITECTURE.md`, `tasks/0708-*.md`
