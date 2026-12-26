---
id: 0870
title: "The bundle and guest rules for a record are split by group, before the collector series"
status: done
priority: p1
size: s
depends:
branch: t3/task-0870
---

## Why

Architecture review 16 (2026-12-26), M1. `crates/lw-store/src/evidence/redact/records.rs` has 490 of 500 lines. Each new stored field costs about 2 lines there, and about ten collector tasks add fields.

## Done when

- [x] The rules of the bundle and of the guest view are split by record group. No output changes: no golden file, no compat list, no API type changes.
- [x] The tests `redact_tests.rs`, `api/tests/guest_view.rs` and `lw-store/src/compat_tests.rs` are split by group in the same way; no test and no assertion is lost.
- [x] The build still stops on a new field: no `..` and no `_ =>` in these rules.
- [x] Subtraction: the `.put("x", x)` chains of `redact/transport.rs` and `redact/cpu.rs` go, if a test proves the equal output first; the destructuring stays.
- [x] Subtraction: both `#[rustfmt::skip]` and the task history at the top of `guest_view.rs` go.

## How to check

The tests that exist, plus one comparison of the old and the new output for a record with each field set. No golden change.

Files you own: `crates/lw-store/src/evidence/**`, `crates/lw-store/src/compat_tests.rs`, `crates/lw-store/src/compat_tests/**`, `crates/lw-web/src/api/guest_view.rs`, `crates/lw-web/src/api/guest_view/**`, `crates/lw-web/src/api/tests/**`, `tasks/0870-*.md`

## Follow-ups

- `docs/ARCHITECTURE.md` (sections on the guest view and the bundle) names `records.rs` and `events.rs` only. The field rules
  of a record are now also in `sample.rs`, `wifi.rs`, `host.rs` and `counters.rs` of both folders.
- `guest_sessions.rs` and `guest_places.rs` have nine more `#[rustfmt::skip]` for the size rule.
