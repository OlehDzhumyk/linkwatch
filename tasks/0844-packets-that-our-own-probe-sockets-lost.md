---
id: 0844
title: "Linux: packets that our own probe sockets lost"
status: todo
priority: p2
size: s
depends: 0683
branch:
---

## Why

Item V17 of `docs/design/collection-inventory.md`, split from 0683. A full receive buffer of our own socket looks like loss in the network. It is a fault of the observer.

## Done when

- [ ] Lost packets of each own probe socket (`SO_MEMINFO`), by path and probe. A test fills the buffer of a socket and gets a count above 0.
- [ ] A kernel with a shorter or longer `SO_MEMINFO` answer does not stop the program (the getter of nix checks the length with `assert_eq!`).
- [ ] An echo socket is read before its close, also on a timeout and an error.
- [ ] A TCP socket and macOS give `not_built` or missing, never 0.
- [ ] No probe result changes and no tick waits for the read. Collect only: no finding, no golden change.

## How to check

Tests, each red without the change; the checks of AGENTS.md "Verifying". Not beside 0668, 0669, 0688 or 0702.

Files you own: new `crates/lw-sense/src/probe/own_drops.rs`, `crates/lw-sense/src/probe/**`, `crates/lw-model/src/model/transport_counters.rs`, `docs/CONTRACTS.md`, `CHANGELOG.md`, `tasks/0844-*.md`
