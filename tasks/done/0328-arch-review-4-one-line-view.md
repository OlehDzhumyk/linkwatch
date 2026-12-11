---
id: 0328
title: Session format: one light line view for version and seq in every reader (arch review 4 should 1-3)
status: done
priority: p1
size: m
depends:
branch: t3/task-0328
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

- [x] One light view `{v, seq}` in `stored_line.rs` (one `readable(v)` rule) serves `from_line`,
      the cap count, the seed and the web counts. A newer line is never counted as kept.
- [x] Test rows: a v2 line without the v1 fields is `Newer`; the downgrade input above keeps the
      100 readable v1 lines; the events and minutes endpoints name the newer lines (web API, live).
- [x] Hit every surface: CLI report, web API (ts-rs bindings), live monitor; CHANGELOG Unreleased.
- [x] No golden change; the cap.rs:10-16 doc matches.
- Owned files: `crates/lw-model/**`, `crates/lw-session/**`, `crates/lw-web/**`, `src/web/ui/src/**`, `docs/CONTRACTS.md`, `CHANGELOG.md`, `tasks/done/0328-*.md`

## How to check

`TARGET_VOLUME=lw-target-1-0 sh scripts/verify-changed.sh`; each new test fails on master code.

## Notes (lead, 2026-12-06)

- `LineHead {v, seq}` and `readable(v)` in `crates/lw-model/src/stored_line.rs`. The head reads
  only a JSON object (a derived parser took `[1,2]`; the old count test caught it).
- `Envelope::from_line` parses the full envelope first and the head only when that fails: the
  same result as head first, without a second parse of every good line (perf, A11).
- `cap::for_each_line` skips a line that is not readable before the gz dedupe, as the reader
  does; the cap count and the seed `Head` (now with `v`) go through it.
- Web: `newer_lines` in `/api/sessions/{id}/events` and `/api/minutes` (0 for the live session
  in memory). The UI shows neither `cut_lines` nor `newer_lines`; no UI change.
- Surfaces: CLI report and live monitor already named newer lines (`monitor_gaps`); they now
  also name a newer line that renamed a field. Bindings edited by hand; full CI diffs them.
- Tests: `stored_line` (renamed v2 line is Newer; array and missing keys have no head), cap
  downgrade input of the task (keeps seq 51-150, newer 100), web events and minutes rows.
  Each new test fails on a mutant with the old `from_line` and without the `readable` filter
  (Docker run, 4 of 4 fail); the generated ts-rs bindings equal the committed ones.
- Review round 1 (Opus): f1 must (the derived head took `[1,2]`) was already fixed; f2 should
  (newer lines in days that the cut leaves out were counted nowhere) fixed: `Cut.newer_before`
  adds them to `Capped::newer`; f3, f4 nits (doc wording, CHANGELOG under 0237) fixed.

## Follow-ups

- No test of the hop seed with a newer line; the seed goes through `cap::for_each_line`, which
  the cap tests cover (review round 1). (dropped, task 0342: the seed goes through `cap::for_each_line`, which the cap tests cover.)
