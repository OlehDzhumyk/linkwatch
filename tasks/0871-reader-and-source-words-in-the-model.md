---
id: 0871
title: "A new reader or a new `not_seen` word cannot be forgotten: one list in lw-model"
status: todo
priority: p1
size: s
depends: 0870
branch:
---

## Why

Architecture review 16 (2026-12-26), M3 and S3. `redact/codes.rs` turns a forgotten `not_seen` word into `other` in the bundle. A reader that is missing in the lists of `lw-run/src/reader_state.rs` gets no `off` or `not_built` state, and the test takes its expected value from the same constants.

## Done when

- [ ] The group of each `ReaderName` comes from one exhaustive `match`. A new name does not compile until it has a group.
- [ ] One list of the source words, in `lw-model`, for the writer and for the bundle. A test goes over all words and is red when one is missing.
- [ ] The test of the reader lists has its expected value from the enum, not from the lists.
- [ ] `docs/CONTRACTS.md` has one rule for "absent" in the counters: a new field goes into a group where absent means "did not change or not read, see `reader_state`" (S3).
- [ ] No stored value changes. No golden file changes.

## How to check

The tests, each red with a removed entry; the checks of AGENTS.md "Verifying".

Files you own: `crates/lw-model/src/model/reader_state.rs`, new `crates/lw-model/src/model/source_name.rs`, `crates/lw-model/src/model.rs`, `crates/lw-store/src/evidence/redact/codes.rs`, `crates/lw-run/src/reader_state.rs`, `crates/lw-run/src/reader_state/**`, `crates/lw-run/src/counters_task.rs`, `crates/lw-sense/src/run_counters.rs`, `crates/lw-sense/src/run_counters/**`, `crates/lw-sense/src/sentinels.rs`, `crates/lw-sense/src/tx_watchdog.rs`, `docs/CONTRACTS.md`, `tasks/0871-*.md`
