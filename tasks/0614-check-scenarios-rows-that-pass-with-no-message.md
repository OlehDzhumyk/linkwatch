---
id: 0614
title: The scenario check reports rows that it cannot read
status: done
priority: p3
size: s
depends: 0152
branch: t3/task-0614
---

## Why

Review 0152 r1 (`reviews/2026-12-22-0152-claude-opus-5-6-r1.md`). A CI gate must not pass a row that it cannot read.

## Done when

- [x] f1: a row with another number of cells than the header is an error.
- [x] f2: a table row with an id that the script cannot read is an error (for example a new section G or a bold id).
- [x] f3: a duplicate id is an error.
- [x] f4: the text of `docs/FAILURE-SCENARIOS.md` says that a new row is `partial` or `tested`.
- [x] f5: the message prints the text of the status cell. f6: rows `**partial**`, `Partial` and `partial-ish` fail in the self-test.

## How to check

`python3 tools/test_check_scenarios.py`; each new row is red on the old script.
