---
id: 0724
title: "Console 8: find a meter at its new address; a meter in another network"
status: todo
priority: p3
size: s
depends: 0719, 0692, 0761
branch:
---

## Why

A router gives a device a new address after some days. The person must not add the meter again.
Accepted by the owner, 2026-12-23.
Specification: sections 3 and 9 of [docs/design/console-and-meters.md](../docs/design/console-and-meters.md).

Correction, 2026-12-26 (backlog check; it wins over the text of this file): the rule for "the same network" comes from 0761: `same` needs a real MAC. The rule "else subnet and router address" of this file and of `docs/design/console-and-meters.md:254` is old. Correct that document too.

## Done when

- [ ] No answer at the known addresses: the console looks for the known MAC in the neighbour table and tries the address there. It sends no sweep and no broadcast (test: only connections to addresses of this MAC).
- [ ] The signature decides. Test: another device has the MAC of the meter and answers. The meter stays "does not answer", and its stored address does not change.
- [ ] The new address is stored only after a good signature.
- [ ] A meter in another network: "in another network", no load test, no shared start; its own measurement goes on. The rule compares the router MAC, else subnet and router address.
- [ ] Two networks with the same subnet and different routers count as different. Red when only the subnet is compared.
- [ ] macOS: the MAC is not readable. The way is skipped, and the text asks for a new address. The placeholder MAC never matches.
- [ ] No address in the journal above debug level.
- [ ] The brief has the context list of `docs/process/coordinator.md`. No web UI layout.

## How to check

Each check is a test that is red without the change; the checks of AGENTS.md "Verifying".

Files you own: `crates/lw-run/src/meters/**`, `src/cli/meters.rs`, `docs/LIMITS.md`, `CHANGELOG.md`, `tasks/0724-*.md`
