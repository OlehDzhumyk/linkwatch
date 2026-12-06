---
id: 0328
title: Session format: one light line view for version and seq in every reader (arch review 4 should 1-3)
status: todo
priority: p1
size: m
depends:
branch:
---

## Why

Architecture review 4 (`.git/handover/1-0-arch-review-4.md`, 8/10, no must) after 0237, 0325, 0287, 0327 part 1.
The "newer line" rule (CONTRACTS.md, session format) is applied by two parsers that disagree:
- Should 1: `crates/lw-model/src/stored_line.rs:22-24` parses the full `Envelope` before it reads
  `v`. A `"v":2` line with a renamed or removed field becomes `Malformed`, not `Newer`.
- Should 2: `crates/lw-session/src/cap.rs:127-131,155` and `seed.rs:107-111` count newer lines
  that the reader skips. Input: `max_lines=100`, day 1 has 150 v1 lines, day 2 has 100 v2 lines;
  the cut drops day 1 and the report is empty.
- Should 3: `crates/lw-web/src/api/sessions.rs:134` and `api/live.rs:315` return `skipped` and
  `dropped` but not `newer`; a v2 event disappears with no count.
Before any version 2 line exists, every reader must use the same rule (C3).

## Done when

- [ ] One light view `{v, seq}` in `stored_line.rs` (one `readable(v)` rule) serves `from_line`,
      the cap count, the seed and the web counts. A newer line is never counted as kept.
- [ ] Test rows: a v2 line without the v1 fields is `Newer`; the downgrade input above keeps the
      100 readable v1 lines; the events and minutes endpoints name the newer lines (web API, live).
- [ ] Hit every surface: CLI report, web API (ts-rs bindings), live monitor; CHANGELOG Unreleased.
- [ ] No golden change; the cap.rs:10-16 doc matches.
- [ ] Owned files: `crates/lw-model/**`, `crates/lw-session/**`, `crates/lw-web/**`, `src/web/ui/src/**`, `docs/CONTRACTS.md`, `CHANGELOG.md`, `tasks/0328-*.md`

## How to check

`TARGET_VOLUME=lw-target-1-0 sh scripts/verify-changed.sh`; each new test fails on master code.
