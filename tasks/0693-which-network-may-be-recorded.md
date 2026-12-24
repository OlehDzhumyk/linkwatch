---
id: 0693
title: "The rule: which network is it, and may linkwatch store its devices"
status: todo
priority: p1
size: m
depends: 0690
branch:
---

## Why

Owner 2026-12-22: a history of the devices of a network, with a warning, delete, automatic delete and hiding. The owner accepted the specification (D1 a, D2 a, D3 a) and ADR 0026 on 2026-12-22.
Specification: [docs/design/home-devices.md](../docs/design/home-devices.md), section 3. A pure rule in the place of the home rules, so that home is decided in one place only.

## Done when

- [ ] One function gives, for a path: home, other or not known; the identity; whether a stored yes counts; whether a sweep is permitted. It uses `path_state` and does not copy it.
- [ ] The state table of section 3.1 is a table test, with each `HomeState`, with and without a yes, `lan_s` 0 and more, and the switch on and off.
- [ ] Not known: old facts, no router MAC, the placeholder of macOS, a permanent entry, `IfaceRole::Other`, a VRRP address. The task looks for the ranges of other shared router addresses (HSRP) and gives a source for each.
- [ ] A Wi-Fi with the name of the home and another router MAC is never home and gets no sweep (test).
- [ ] A yes for the cable is good for the Wi-Fi of the same router; a new Wi-Fi name asks again (test).
- [ ] The hash `seen` changes with the network, the kind, the options and the version of the warning.
- [ ] No type prints a MAC, a name or an address in `Debug`.

## How to check

The tests, each red without the rule; the checks of AGENTS.md "Verifying". The tests of the home rules do not change.

Files you own: new `crates/lw-core/src/home_network/recording.rs`, new `crates/lw-core/src/home_network/recording_tests.rs`, `crates/lw-core/src/home_network.rs` (the module line and what it must share), `crates/lw-core/src/home_network/setup.rs` (visibility only), `crates/lw-core/src/home_network/subnet.rs` (visibility only), `crates/lw-core/src/limits.rs`, `CHANGELOG.md`, `tasks/0693-*.md`
