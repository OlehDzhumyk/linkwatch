---
id: 0698
title: "Adapter identity: no numbers of the USB hub, a limit for each path, bounded memory"
status: doing
priority: p1
size: s
depends: 0662
branch: t3/task-0698
---

## Why

Findings f1 to f6 of `reviews/2026-12-22-0662-claude-opus-5-6-r1.md`. A stored entry is never corrected, so f1 must be in before the lab host records `adapters`.

## Done when

- [ ] f1: a Wi-Fi adapter whose `device` is the USB device itself gets its own vendor and device number, not the numbers of the hub. The generic driver `usb` is not stored. The report says which drivers do this, from the kernel source.
- [ ] f2: a path that changes 64 times never removes the last entry of another path. The test has a second, stable path.
- [ ] f3: the comment of `adapter_at` and CONTRACTS say that an entry has no end and that a new one can be 10 s late. Each run confirms the entry of each path once, so a reader can see it.
- [ ] f4: a value equal to the last one of its path is not kept in memory.
- [ ] f5: a failed antenna question is asked again at the next looks, with a limit.
- [ ] f6: an entry goes to the store when it is ready; a driver that hangs does not hold the other paths.

## How to check

Tests, each red without the change; full CI on the CI host. No golden file changes.

Files you own: `crates/lw-sense/src/adapter_id.rs`, `crates/lw-sense/src/adapter_id_tests.rs`, `crates/lw-run/src/session_run/adapters.rs`, `crates/lw-store/src/{lib,meta}.rs`, `crates/lw-store/src/tests/meta_adapters.rs`, `crates/lw-model/src/adapter_id.rs`, `crates/lw-model/src/model/session_meta.rs`, `testdata/compat/session-fields.txt`, `docs/CONTRACTS.md`, `CHANGELOG.md`, `tasks/0698-*.md`
