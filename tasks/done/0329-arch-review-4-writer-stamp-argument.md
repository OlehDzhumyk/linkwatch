---
id: 0329
title: lw-store: pass the own-event stamp as an argument; delete Writer::own_at and Writer::now (arch review 4 should 4)
status: done
priority: p2
size: s
depends:
branch: t3/task-0329-on-base
---

## Why

Architecture review 4 (`.git/handover/1-0-arch-review-4.md`, 8/10, no must) after 0237, 0325, 0287, 0327 part 1.
Should 4: `crates/lw-store/src/writer.rs:117-119` keeps the own-event stamp as an `Option` field
that `process` and `maintain` set and clear. A new caller of `write_own` silently gets the write
time; HANDOFF has to warn about it in prose. Subtraction: `Writer::now` (writer.rs:228-230) has one
caller (`rotate_idle`), which needs only the date. writer.rs is at 492/500 lines: extract first
(for example `DiskMode`, writer.rs:27-63).

## Done when

- [x] The stamp is an argument of `check_disk`, `emit_pending_drops` and `write_own`; the field
      `own_at` and `Writer::now` are gone; a caller without a stamp does not compile.
- [x] The 0287 tests (`late_writer.rs`) pass unchanged; writer.rs is smaller than 492 lines.
- Not in this branch (brief 2026-12-07): the coordinator deletes the HANDOFF trap line about `write_own` at merge.
- [x] Owned files: `crates/lw-store/**`, `HANDOFF.md`, `tasks/done/0329-*.md`

## How to check

`TARGET_VOLUME=lw-target-1-0 sh scripts/verify-changed.sh`.
