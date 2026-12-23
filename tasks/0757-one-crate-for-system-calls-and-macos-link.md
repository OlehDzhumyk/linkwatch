---
id: 0757
title: "macOS observer, part 1b: one small crate for system calls, and the link readers"
status: todo
priority: p1
size: m
depends: 0612
branch:
---

## Why

Split from 0678 (coordinator, 2026-12-23). Accepted by the owner, 2026-12-23: one small crate may use `unsafe`, and the macOS service runs as its own user. Starts after the pause ([docs/design/platform-facts.md](../docs/design/platform-facts.md), section 5).
The workspace forbids `unsafe`. Without it a Mac gives no byte counters, no link state, no boot id, no TCP values, no Wi-Fi and no CPU load, and Windows gives almost nothing.

## Done when

- [ ] An ADR names the crate, what it may hold, and the rule for each block: a safe function around it, a comment that proves it, a test. All other crates keep `forbid`.
- [ ] README says the truth about `unsafe`: today it says that linkwatch has none of its own.
- [ ] The crate holds only system calls: no rule, no format, no decision. Existing safe crates of other authors were compared first, with the reason for the choice.
- [ ] Link state, address and route events, and interface counters of macOS come through it. Bytes come from `IFDATA_GENERAL`, because the other source cuts them to 32 bits (MF10). A row has a counter above 4 GiB.
- [ ] V72: multicast, drops, collisions and MTU. V82: EEE and flow control flags (docs/design/collection-inventory.md).
- [ ] After a lost message the reader reads the full state again (MF13). An interface that goes away between name and index gives "missing", not an error of the run.
- [ ] Linux gives the same bytes and results. No golden file changes.

## How to check

The tests on the development Mac (Wi-Fi stays on, no setting changes); the portable checks; full CI. The review looks at each `unsafe` block by itself.
Brief: item 3 of the brief of 0678.

Files you own: the new crate, `Cargo.toml`, `Cargo.lock`, `crates/lw-sense/**` without `probe/`, `docs/adr/**`, `docs/ARCHITECTURE.md`, `CHANGELOG.md`, `tasks/0757-*.md`
