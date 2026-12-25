---
id: 0850
title: "A reader gets each line when a day file is exchanged under it"
status: todo
priority: p2
size: s
depends: 0802
branch:
---

## Why

Review of 0802, round 1 (`reviews/*-0802-*-r1.md`, f3, f4, f6). No line on the disk is lost. But a reader that is open during the exchange of the two files of a day can miss lines until it opens the session again.

## Done when

- [ ] f4: a report or an export that listed the day before the exchange reads all lines, also when the plain file is gone when it opens it (now: 60 of 100, `skipped` 1).
- [ ] f3: an open live view shows the lines that the exchange puts back, each line one time (now: 190 of 200). The module text of `crates/lw-session/src/live.rs` is true.
- [ ] f6: repeats inside a whole `.gz` of an old version are read one time, or `docs/LIMITS.md` says that they are read two times.
- [ ] Round 2, f1: `crates/lw-store/src/compress.rs` and D12 say that a line over 4 MiB can also be dropped on a day without a `.gz`, after a stop between the rename and the delete.

## How to check

One test for each row of the table in f3, and one test that compresses the day between two reads. Each is red before the change. The load on the measuring host does not grow for a usual day.
